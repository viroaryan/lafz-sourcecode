package app.lafz

import android.content.Context
import android.media.AudioAttributes
import android.os.Build
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.VibrationEffect.Composition
import android.os.Vibrator
import android.os.VibratorManager

/** What a moment feels like. Each has one meaning everywhere in the app, so the hand learns them without looking. */
enum class Feel {
    /** The microphone opens: a push that rises into a click. */
    Open,
    /** Let go early: now it listens by itself. */
    Lock,
    /** The microphone closes: one firm click. */
    Close,
    /** The text is in: two light steps up. */
    Done,
    /** The finger is far enough to throw it away, and back again. */
    Edge,
    /** Thrown away: a dull drop. */
    Drop,
    /** Something needs attention: two dull knocks. */
    Problem,
    /** A key, a tab, a choice. */
    Key,
    /** One step of many: the cursor moving, letters going. */
    Step,
}

class Haptics(ctx: Context, private val store: Store) {
    private val v: Vibrator = if (Build.VERSION.SDK_INT >= 31) ctx.getSystemService(VibratorManager::class.java).defaultVibrator
        else @Suppress("DEPRECATION") (ctx.getSystemService(Context.VIBRATOR_SERVICE) as Vibrator)

    private class P(val id: Int, val scale: Float, val delay: Int = 0, val api: Int = 30)

    /** For motors that play the fine effects of Android 11 and later. */
    private val fine: Map<Feel, List<P>> = if (Build.VERSION.SDK_INT < 30) emptyMap() else mapOf(
        Feel.Open to listOf(P(Composition.PRIMITIVE_QUICK_RISE, .55f), P(Composition.PRIMITIVE_CLICK, .9f)),
        Feel.Lock to listOf(P(Composition.PRIMITIVE_TICK, .8f), P(Composition.PRIMITIVE_TICK, .5f, 50)),
        Feel.Close to listOf(P(Composition.PRIMITIVE_CLICK, 1f)),
        Feel.Done to listOf(P(Composition.PRIMITIVE_TICK, .45f), P(Composition.PRIMITIVE_CLICK, .75f, 70)),
        Feel.Edge to listOf(P(Composition.PRIMITIVE_TICK, 1f)),
        Feel.Drop to listOf(P(Composition.PRIMITIVE_QUICK_FALL, .7f), P(Composition.PRIMITIVE_THUD, .5f, 0, 31)),
        Feel.Problem to listOf(P(Composition.PRIMITIVE_THUD, .6f, 0, 31), P(Composition.PRIMITIVE_THUD, .6f, 90, 31)),
        Feel.Key to listOf(P(Composition.PRIMITIVE_CLICK, .4f)),
        Feel.Step to listOf(P(Composition.PRIMITIVE_LOW_TICK, .6f, 0, 31)),
    )
    /** For motors that only know how strong and how long: off, on, off, on… in ms, with strengths. */
    private val plain: Map<Feel, Pair<LongArray, IntArray>> = mapOf(
        Feel.Open to (longArrayOf(0, 14, 0, 14) to intArrayOf(0, 70, 0, 200)),
        Feel.Lock to (longArrayOf(0, 8, 50, 8) to intArrayOf(0, 150, 0, 100)),
        Feel.Close to (longArrayOf(0, 16) to intArrayOf(0, 220)),
        Feel.Done to (longArrayOf(0, 8, 70, 14) to intArrayOf(0, 90, 0, 170)),
        Feel.Edge to (longArrayOf(0, 10) to intArrayOf(0, 180)),
        Feel.Drop to (longArrayOf(0, 30) to intArrayOf(0, 90)),
        Feel.Problem to (longArrayOf(0, 28, 90, 28) to intArrayOf(0, 140, 0, 140)),
        Feel.Key to (longArrayOf(0, 9) to intArrayOf(0, 100)),
        Feel.Step to (longArrayOf(0, 6) to intArrayOf(0, 60)),
    )
    private val effects = HashMap<Pair<Feel, Touch>, VibrationEffect?>()

    fun play(f: Feel, touch: Touch = store.settings.value.touch) {
        if (touch == Touch.Off || !v.hasVibrator()) return
        val e = effects.getOrPut(f to touch) { make(f, touch.scale) } ?: return
        // as touch feedback, it follows the phone's own vibration setting
        if (Build.VERSION.SDK_INT >= 33) v.vibrate(e, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_TOUCH))
        else @Suppress("DEPRECATION") v.vibrate(e, AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).build())
    }

    private fun make(f: Feel, strength: Float): VibrationEffect? {
        if (Build.VERSION.SDK_INT >= 30) {
            val p = fine.getValue(f).filter { it.api <= Build.VERSION.SDK_INT }
            if (p.isNotEmpty() && v.areAllPrimitivesSupported(*p.map { it.id }.toIntArray())) {
                val c = VibrationEffect.startComposition()
                p.forEach { c.addPrimitive(it.id, (it.scale * strength).coerceIn(0.05f, 1f), it.delay) }
                return c.compose()
            }
        }
        val (t, a) = plain.getValue(f)
        if (v.hasAmplitudeControl()) return VibrationEffect.createWaveform(t, a.map { (it * strength).toInt().coerceIn(0, 255) }.toIntArray(), -1)
        // a motor that is only on or off: the maker's own tuned clicks are the best it can do
        if (Build.VERSION.SDK_INT >= 29) return VibrationEffect.createPredefined(when (f) {
            Feel.Open, Feel.Close, Feel.Key -> VibrationEffect.EFFECT_CLICK
            Feel.Done, Feel.Problem -> VibrationEffect.EFFECT_DOUBLE_CLICK
            else -> VibrationEffect.EFFECT_TICK
        })
        return VibrationEffect.createWaveform(t, -1)
    }
}
