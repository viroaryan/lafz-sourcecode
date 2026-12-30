package app.lafz

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.MediaRecorder
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONObject
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingQueue
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.sqrt

const val RATE = 16_000

interface Source {
    fun read(to: FloatArray): Int
    fun close()
}

sealed interface Phase {
    data object Idle : Phase
    /** [byItself]: hands-free, until the button is tapped. */
    data class Listening(val byItself: Boolean, val since: Long) : Phase
    data object Writing : Phase
}

/** The last loudness values, 0 to 1, one for every [BAR_MS]; what the voice line draws. */
class Levels {
    val bars = FloatArray(96)
    @Volatile var count = 0L; private set
    @Volatile var at = 0L; private set
    fun add(v: Float) { bars[(count % bars.size).toInt()] = v; at = SystemClock.uptimeMillis(); count++ }
    fun clear() { bars.fill(0f); count = 0; at = 0 }
    companion object { const val BAR_MS = 60 }
}

/** One dictation at a time, from an open microphone to finished text. Call from the main thread. */
class Speech(private val ctx: Context, private val store: Store) {
    private val _phase = MutableStateFlow<Phase>(Phase.Idle)
    val phase: StateFlow<Phase> = _phase
    val levels = Levels()
    private val _live = MutableStateFlow("")
    /** What was said so far, as it will be written; it can still change. */
    val live: StateFlow<String> = _live
    /** Who is listening: the keyboard, the bubble or the app. */
    var owner by mutableStateOf<Any?>(null); private set
    private val main = Handler(Looper.getMainLooper())
    private val engine = Executors.newSingleThreadExecutor { Thread(it, "lafz-engine").apply { priority = Thread.MAX_PRIORITY } }
    private var loaded = false // engine thread only
    private var session: Session? = null

    /** @param text empty when no words were heard. @param wait ms from letting go to the text. */
    class Result(val text: String, val seconds: Float, val wait: Long, val problem: String? = null)
    private class Session(val want: String, val done: (Result) -> Unit) {
        val sound = LinkedBlockingQueue<FloatArray>()
        @Volatile var stopAt = 0L
        @Volatile var dropped = false
    }

    val allowed get() = ctx.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

    /** Gets the models ready before they are needed. */
    fun warm() { words(); engine.execute { try { load() } catch (_: Throwable) {} } }

    private val writer = Executors.newSingleThreadExecutor { Thread(it, "lafz-writer") }
    private var worded = false // main thread only
    /** The word lists, for typing. */
    private fun words() {
        if (worded) return
        worded = true
        writer.execute {
            try {
                Native.ready(File(ctx.noBackupFilesDir, "models").path)
                main.post { store.learned.forEach { (w, n) -> if (n >= 2) Native.learn(w, n) } }
            } catch (e: Throwable) { android.util.Log.e("Lafz", "words", e) }
        }
    }
    /** Typed text in another language; "auto" puts it right in its own. The answer is null when it can't be done. */
    fun convert(text: String, script: String, place: Place, done: (String?) -> Unit) {
        words()
        // typed text keeps its marks, whatever the tone of the app
        val want = store.settings.value.copy(tones = mapOf(place to "natural")).want(place, script)
        writer.execute {
            val r = try { unpack(); Native.convert(text, want).ifBlank { null } } catch (e: Throwable) { android.util.Log.e("Lafz", "convert", e); null }
            main.post { done(r) }
        }
    }

    fun start(by: Any, place: Place, done: (Result) -> Unit): Boolean {
        if (session != null || _phase.value != Phase.Idle) return false
        val s = Session(store.settings.value.want(place), done)
        session = s
        owner = by
        levels.clear(); _live.value = ""
        _phase.value = Phase.Listening(false, SystemClock.uptimeMillis())
        Thread({ record(s) }, "lafz-mic").apply { priority = Thread.MAX_PRIORITY }.start()
        engine.execute { hear(s) }
        // a translation may be needed: read its model while the user talks
        if (store.settings.value.script != "auto") writer.execute { try { unpack(); Native.warm(s.want) } catch (_: Throwable) {} }
        return true
    }
    fun byItself() { (_phase.value as? Phase.Listening)?.let { _phase.value = it.copy(byItself = true) } }
    fun stop() {
        val s = session ?: return
        s.stopAt = SystemClock.uptimeMillis()
        _phase.value = Phase.Writing
    }
    fun cancel() {
        session?.dropped = true
        session = null
        _phase.value = Phase.Idle; _live.value = ""
    }

    private fun record(s: Session) {
        val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_EXCLUSIVE)
            .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANT).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()).build()
        val am = ctx.getSystemService(AudioManager::class.java)
        var src: Source? = null
        try {
            src = testSource(ctx) ?: microphone()
            am.requestAudioFocus(focus) // music makes room while the user talks
            val buf = FloatArray(RATE / 50)
            var loud = 0f; var n = 0
            val end = SystemClock.uptimeMillis() + 15 * 60_000
            while (!s.dropped) {
                val now = SystemClock.uptimeMillis()
                // the end of the last word comes after the finger lifts
                if (s.stopAt > 0 && now > s.stopAt + 180) break
                if (now > end) { main.post { if (session === s && s.stopAt == 0L) stop() } }
                val k = src.read(buf)
                if (k < 0) throw IllegalStateException("The microphone stopped.")
                if (k == 0) continue
                s.sound.put(buf.copyOf(k))
                var e = 0f
                for (i in 0 until k) e += buf[i] * buf[i]
                loud = max(loud, sqrt(e / k)); n += k
                if (n >= RATE * Levels.BAR_MS / 1000) {
                    // -54 dB is a quiet room, -12 dB a loud voice
                    levels.add(((20 * log10(max(loud, 1e-6f)) + 54) / 42).coerceIn(0f, 1f)); loud = 0f; n = 0
                }
            }
        } catch (e: Exception) {
            if (s.sound.isEmpty()) problem(s, "The microphone is not available. Another app may be using it.")
        } finally {
            src?.close()
            am.abandonAudioFocusRequest(focus)
            s.sound.put(END)
        }
    }

    private fun hear(s: Session) {
        try {
            load()
            Native.start(s.want)
            var behind = 0
            while (true) {
                val x = s.sound.take()
                if (x === END) break
                if (behind == 0 && s.stopAt > 0) behind = s.sound.size + 1
                if (s.dropped) continue
                Native.push(x, x.size)
                // only when the listening has caught up: the text at the end must not wait for the one in between
                if (s.stopAt == 0L && s.sound.size < 4) Native.glance(s.want)?.let { t -> main.post { if (session === s) _live.value = t } }
            }
            if (s.dropped) return Native.cancel()
            val caught = SystemClock.uptimeMillis() - s.stopAt
            val j = JSONObject(Native.finish(s.want))
            val r = Result(j.getString("text"), j.getDouble("seconds").toFloat(), if (s.stopAt > 0) SystemClock.uptimeMillis() - s.stopAt else 0)
            android.util.Log.i("Lafz", "${r.seconds} s of speech, text ${r.wait} ms after the end (${behind * 20} ms of sound behind, caught up at $caught ms)")
            main.post { end(s, r) }
        } catch (e: Throwable) {
            android.util.Log.e("Lafz", "dictation", e)
            problem(s, "The speech engine could not start. Restart Lafz, or reinstall it.")
        }
    }
    private fun problem(s: Session, text: String) { main.post { end(s, Result("", 0f, 0, text)) } }
    private fun end(s: Session, r: Result) {
        if (session !== s) return
        s.dropped = true
        session = null
        _phase.value = Phase.Idle; _live.value = ""
        s.done(r)
    }

    /** The models are packed in the app; the engine reads them from files. */
    @Synchronized private fun unpack(): File {
        val dir = File(ctx.noBackupFilesDir, "models")
        val version = ctx.packageManager.getPackageInfo(ctx.packageName, 0).lastUpdateTime.toString()
        val mark = File(dir, "version")
        if (!mark.exists() || mark.readText() != version) {
            dir.deleteRecursively(); dir.mkdirs()
            for (f in ctx.assets.list("models")!!) ctx.assets.open("models/$f").use { i -> File(dir, f).outputStream().use { i.copyTo(it, 1 shl 18) } }
            mark.writeText(version)
        }
        return dir
    }
    private fun load() {
        if (loaded) return
        Native.load(unpack().path, (Runtime.getRuntime().availableProcessors() / 2).coerceIn(2, 4))
        loaded = true
    }

    @SuppressLint("MissingPermission")
    private fun microphone(): Source {
        val f = AudioFormat.Builder().setSampleRate(RATE).setChannelMask(AudioFormat.CHANNEL_IN_MONO).setEncoding(AudioFormat.ENCODING_PCM_FLOAT).build()
        val min = AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_FLOAT)
        val r = AudioRecord.Builder().setAudioSource(MediaRecorder.AudioSource.VOICE_RECOGNITION).setAudioFormat(f).setBufferSizeInBytes(max(min, RATE * 4)).build()
        check(r.state == AudioRecord.STATE_INITIALIZED)
        r.startRecording()
        check(r.recordingState == AudioRecord.RECORDSTATE_RECORDING)
        return object : Source {
            override fun read(to: FloatArray) = r.read(to, 0, to.size, AudioRecord.READ_BLOCKING)
            override fun close() { runCatching { r.stop() }; r.release() }
        }
    }
    private companion object { val END = FloatArray(0) }
}
