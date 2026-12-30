package app.lafz

import android.content.Context
import android.util.AtomicFile
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.concurrent.Executors

data class Entry(val from: String, val to: String)
data class Settings(
    val script: String = "auto",
    val tones: Map<Place, String> = mapOf(Place.Email to "formal", Place.Work to "natural", Place.Personal to "casual", Place.Other to "natural"),
    val words: List<Entry> = emptyList(),
    val snippets: List<Entry> = emptyList(),
    val touch: Touch = Touch.Full,
    val history: Boolean = true,
    val setupDone: Boolean = false,
    val theme: Theme = Theme.Cream,
    /** The keyboard opens ready to talk, not to type. */
    val voiceFirst: Boolean = false,
    /** What the keys type: English letters (English, Hinglish), or Hindi. */
    val hindiKeys: Boolean = false,
    /** Hindi is typed in English letters and becomes Devanagari. */
    val hindiByRoman: Boolean = false,
    val numberRow: Boolean = false,
    val height: Height = Height.Normal,
    val correct: Boolean = true,
    val glide: Boolean = true,
    val sound: Boolean = false,
    /** How the user wants to use Lafz: as the keyboard, as the bubble, or both. Null in settings from before this was asked. */
    val keys: Boolean? = null,
    val bubble: Boolean = false,
    /** The bubble's service was on when it was last looked at. */
    val served: Boolean = false,
    val bubbleSize: Float = .4f,
    val bubbleSolid: Float = 1f,
    val bubbleRight: Boolean = true,
    /** From the top of the screen, 0 to 1; below 0: just above the keyboard. */
    val bubbleY: Float = -1f,
    val emoji: List<String> = emptyList(),
) {
    /** What the engine needs to know for one dictation. */
    fun want(place: Place, script: String = this.script): String = JSONObject().put("script", script).put("tone", tones[place] ?: "natural")
        .put("words", words.json()).put("snippets", snippets.json()).toString()
}
enum class Touch(val label: String, val scale: Float) { Off("Off", 0f), Soft("Soft", .5f), Full("Strong", 1f) }
enum class Height(val label: String, val row: Int) { Low("Low", 52), Normal("Normal", 58), High("High", 64) }
enum class Theme(val label: String) { Cream("Cream"), Dark("Forest"), System("As phone") }
data class Said(val at: Long, val text: String, val words: Int, val seconds: Float)
data class History(val items: List<Said> = emptyList(), val words: Long = 0, val seconds: Double = 0.0)

private fun List<Entry>.json() = JSONArray().also { a -> forEach { a.put(JSONObject().put("from", it.from).put("to", it.to)) } }
private fun JSONArray?.entries() = if (this == null) emptyList() else List(length()) { getJSONObject(it).let { e -> Entry(e.optString("from"), e.optString("to")) } }

/** Settings and history, in two small files that never leave the phone. */
class Store(ctx: Context) {
    private val disk = Executors.newSingleThreadExecutor()
    private val settingsFile = AtomicFile(File(ctx.filesDir, "settings.json"))
    private val learnedFile = AtomicFile(File(ctx.filesDir, "learned.json"))
    private val historyFile = AtomicFile(File(ctx.filesDir, "history.json"))
    private val _settings = MutableStateFlow(read(settingsFile, Settings()) { j ->
        Settings(
            j.optString("script", "auto"),
            Place.entries.associateWith { p -> j.optJSONObject("tones")?.optString(p.name)?.ifEmpty { null } ?: Settings().tones.getValue(p) },
            j.optJSONArray("words").entries(), j.optJSONArray("snippets").entries(),
            Touch.entries.find { it.name == j.optString("touch") } ?: Touch.Full,
            j.optBoolean("history", true), j.optBoolean("setupDone"),
            Theme.entries.find { it.name == j.optString("theme") } ?: Theme.Cream,
            j.optBoolean("voiceFirst"), j.optBoolean("hindiKeys"), j.optBoolean("hindiByRoman"), j.optBoolean("numberRow"), Height.entries.find { it.name == j.optString("height") } ?: Height.Normal, j.optBoolean("correct", true), j.optBoolean("glide", true), j.optBoolean("sound"),
            if (j.has("keys")) j.getBoolean("keys") else null, j.optBoolean("bubble"), j.optBoolean("served"), j.optDouble("bubbleSize", .4).toFloat(), j.optDouble("bubbleSolid", 1.0).toFloat(), j.optBoolean("bubbleRight", true), j.optDouble("bubbleY", -1.0).toFloat(),
            j.optString("emoji").split(' ').filter { it.isNotEmpty() },
        )
    })
    private val _history = MutableStateFlow(read(historyFile, History()) { j ->
        val a = j.optJSONArray("items") ?: JSONArray()
        History(List(a.length()) { a.getJSONObject(it).let { i -> Said(i.getLong("at"), i.getString("text"), i.optInt("words"), i.optDouble("seconds").toFloat()) } },
            j.optLong("words"), j.optDouble("seconds", 0.0))
    })
    val settings: StateFlow<Settings> = _settings
    val history: StateFlow<History> = _history

    /** Words the user types that are in no list, and how often. */
    val learned: MutableMap<String, Int> = LinkedHashMap(read(learnedFile, emptyMap()) { j -> j.keys().asSequence().associateWith { j.getInt(it) } })
    private var kept = 0
    /** Seen twice, or kept on purpose, a word is suggested and never corrected. */
    fun learn(word: String, times: Int) {
        val n = (learned.remove(word) ?: 0) + times
        learned[word] = n // the newest at the end
        if (learned.size > 3000) learned.remove(learned.keys.first())
        if (n >= 2) Native.learn(word, if (n == times) n else 1)
        if (++kept % 5 == 0 || times > 1) keepLearned()
    }
    fun keepLearned() { val now = LinkedHashMap(learned); write(learnedFile) { JSONObject(now as Map<*, *>) } }
    fun unlearn() { learned.clear(); Native.learn("", 0); keepLearned() }

    fun change(f: (Settings) -> Settings) {
        val s = f(_settings.value)
        _settings.value = s
        write(settingsFile) {
            JSONObject().put("script", s.script).put("tones", JSONObject().also { t -> s.tones.forEach { (p, v) -> t.put(p.name, v) } })
                .put("words", s.words.json()).put("snippets", s.snippets.json()).put("touch", s.touch.name).put("history", s.history).put("setupDone", s.setupDone)
                .put("theme", s.theme.name).put("voiceFirst", s.voiceFirst).put("hindiKeys", s.hindiKeys).put("hindiByRoman", s.hindiByRoman).put("numberRow", s.numberRow).put("correct", s.correct).put("glide", s.glide).put("sound", s.sound)
                .put("keys", s.keys).put("bubble", s.bubble).put("served", s.served).put("height", s.height.name).put("bubbleSize", s.bubbleSize.toDouble()).put("bubbleSolid", s.bubbleSolid.toDouble()).put("bubbleRight", s.bubbleRight).put("bubbleY", s.bubbleY.toDouble()).put("emoji", s.emoji.joinToString(" "))
        }
    }

    /** Counts it, and keeps the text unless the user or the app being typed in asked not to. */
    fun add(text: String, seconds: Float, keep: Boolean) {
        val n = text.split(Regex("\\s+")).count { it.isNotEmpty() }
        val h = _history.value
        val item = Said(System.currentTimeMillis(), text, n, seconds)
        save(History(if (keep && _settings.value.history) (listOf(item) + h.items).take(500) else h.items, h.words + n, h.seconds + seconds))
    }
    fun forget(at: Long) = save(_history.value.let { it.copy(items = it.items.filter { i -> i.at != at }) })
    fun restore(item: Said) = save(_history.value.let { it.copy(items = (it.items + item).sortedByDescending { i -> i.at }) })
    fun forgetAll() = save(History())

    private fun save(h: History) {
        _history.value = h
        write(historyFile) {
            JSONObject().put("words", h.words).put("seconds", h.seconds).put("items", JSONArray().also { a ->
                h.items.forEach { a.put(JSONObject().put("at", it.at).put("text", it.text).put("words", it.words).put("seconds", it.seconds.toDouble())) }
            })
        }
    }
    private fun write(f: AtomicFile, make: () -> JSONObject) = disk.execute {
        val o = f.startWrite()
        try { o.write(make().toString().toByteArray()); f.finishWrite(o) } catch (_: Exception) { f.failWrite(o) }
    }
    private fun <T> read(f: AtomicFile, none: T, parse: (JSONObject) -> T): T =
        try { parse(JSONObject(String(f.readFully()))) } catch (_: Exception) { none }
}
