package app.lafz

import android.os.SystemClock
import android.provider.Settings.Global
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.selection.selectable
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import kotlin.math.max
import kotlin.math.pow

val SCRIPTS = listOf("auto" to "Auto", "english" to "English", "hinglish" to "Hinglish", "hindi" to "हिन्दी")

@Composable
fun stillness(): Boolean {
    val ctx = LocalContext.current
    return remember { Global.getFloat(ctx.contentResolver, Global.ANIMATOR_DURATION_SCALE, 1f) == 0f }
}

/** The languages to write in. */
@Composable
fun Scripts(script: String, onScript: (String) -> Unit, modifier: Modifier = Modifier) {
    val c = LocalInk.current
    val hand = LocalFeel.current
    val at by animateFloatAsState(SCRIPTS.indexOfFirst { it.first == script }.coerceAtLeast(0).toFloat(), spring(.72f, 460f), label = "script")
    BoxWithConstraints(modifier.height(40.dp)) {
        val w = maxWidth / SCRIPTS.size
        Box(Modifier.graphicsLayer { translationX = at * w.toPx() }.width(w).fillMaxHeight().padding(horizontal = 3.dp).clip(leafy(18.dp)).background(c.leaf))
        Row { for ((id, name) in SCRIPTS) Box(Modifier.width(w).fillMaxHeight().selectable(id == script, remember { MutableInteractionSource() }, null, role = Role.RadioButton) { hand(Feel.Key); onScript(id) }, Alignment.Center) {
            T(name, if (id == script) Type.Strong else Type.Body, if (id == script) OnLeaf else c.soft, lines = 1)
        } }
    }
}

/** The voice while the user talks; a slow swell while the text is written. */
@Composable
fun Waves(phase: Phase, levels: Levels, modifier: Modifier = Modifier, step: androidx.compose.ui.unit.Dp = 9.dp) {
    val c = LocalInk.current
    val still = stillness()
    var now by remember { mutableLongStateOf(0L) }
    LaunchedEffect(Unit) { while (true) withFrameNanos { now = SystemClock.uptimeMillis() } }
    Canvas(modifier) {
        now // redraw on every frame
        val s = step.toPx(); val pen = s * .5f; val mid = size.height / 2; val room = size.height / 2 - pen / 2
        val n = levels.count
        val slide = if (n == 0L) 0f else ((SystemClock.uptimeMillis() - levels.at) / Levels.BAR_MS.toFloat()).coerceIn(0f, 1f)
        val shown = (size.width / s).toInt().coerceAtMost(levels.bars.size - 1)
        for (k in 0..shown) {
            val writing = phase == Phase.Writing
            val x = size.width - pen / 2 - (k + if (still || writing) 0f else slide) * s
            if (x < pen / 2) break
            val i = n - 1 - k
            val v = if (writing) .12f + .2f * (1 + kotlin.math.sin(now / 130f + k * .55f)) / 2 else if (i < 0) 0f else levels.bars[(i % levels.bars.size).toInt()].pow(1.3f) * if (k == 0 && !still) slide else 1f
            val len = max(v * room, .5f)
            // the newest is the strongest green
            drawLine(lerp(c.accent, c.leaf, (k / (shown * .7f)).coerceIn(0f, 1f)), Offset(x, mid - len), Offset(x, mid + len), pen, StrokeCap.Round)
        }
    }
}

/**
 * The leaf to talk with; the voice moves in it. Hold it and let go to finish; tap it to talk hands-free and tap again to
 * finish; slide off to the left to throw the dictation away.
 */
@Composable
fun Talk(speech: Speech, begin: () -> Boolean, onEdge: (Boolean) -> Unit, modifier: Modifier = Modifier, leaf: androidx.compose.ui.unit.Dp = 92.dp, room: androidx.compose.ui.unit.Dp = 126.dp, onTap: () -> Unit = {}) {
    val c = LocalInk.current
    val hand = LocalFeel.current
    val phase by speech.phase.collectAsPhase()
    val go by rememberUpdatedState(begin)
    val edge by rememberUpdatedState(onEdge)
    val tapped by rememberUpdatedState(onTap)
    val scope = rememberCoroutineScope()
    var down by remember { mutableStateOf(false) }
    val slide = remember { Animatable(0f) }
    val press by animateFloatAsState(if (down) .92f else 1f, spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessMediumLow), label = "press")
    val open by animateFloatAsState(if (phase is Phase.Listening) 1f else 0f, spring(.6f, 380f), label = "open")
    val busy by animateFloatAsState(if (phase == Phase.Writing) 1f else 0f, tween(180), label = "busy")
    var loud by remember { mutableFloatStateOf(0f) }
    val bars = remember { FloatArray(4) }
    var now by remember { mutableLongStateOf(0L) }
    if (phase != Phase.Idle) LaunchedEffect(Unit) {
        while (true) withFrameNanos {
            now = SystemClock.uptimeMillis()
            val l = speech.levels
            for (i in 0..3) {
                val k = l.count - 1 - (3 - i) * 2
                val v = if (k >= 0) l.bars[(k % l.bars.size).toInt()] else 0f
                bars[i] += (v - bars[i]) * if (v > bars[i]) .4f else .14f
            }
            loud += (bars.max() - loud) * .25f
        }
    } else { loud = 0f; bars.fill(0f) }

    Box(
        modifier.size(room).semantics {
            role = Role.Button
            contentDescription = if (phase is Phase.Listening) "Finish and write" else "Talk"
            onClick {
                if (speech.phase.value is Phase.Listening) { hand(Feel.Close); speech.stop() } else if (go()) { speech.byItself(); tapped() }
                true
            }
        }.pointerInput(Unit) {
            val cancelAt = 88.dp.toPx()
            awaitEachGesture {
                val first = awaitFirstDown()
                first.consume()
                val p = speech.phase.value
                if (p == Phase.Writing) return@awaitEachGesture
                down = true
                if (p is Phase.Listening) { hand(Feel.Close); speech.stop(); while (awaitPointerEvent().changes.any { it.pressed }) Unit; down = false; return@awaitEachGesture }
                if (!go()) { down = false; return@awaitEachGesture }
                val t = SystemClock.uptimeMillis()
                var dx = 0f; var out = false; var lost = false
                while (true) {
                    val e = awaitPointerEvent().changes.firstOrNull { it.id == first.id } ?: run { lost = true; null } ?: break
                    if (!e.pressed) { lost = e.isConsumed; e.consume(); break }
                    dx = (dx + e.positionChange().x); e.consume()
                    val shown = dx.coerceIn(-cancelAt * 1.25f, 0f)
                    scope.launch { slide.snapTo(shown) }
                    if ((dx < -cancelAt) != out) { out = !out; hand(Feel.Edge); edge(out) }
                }
                down = false
                scope.launch { slide.animateTo(0f, spring(.6f, 400f)) }
                edge(false)
                if (speech.phase.value !is Phase.Listening) return@awaitEachGesture
                when {
                    out || lost -> { hand(Feel.Drop); speech.cancel() }
                    SystemClock.uptimeMillis() - t < 320 -> { hand(Feel.Lock); speech.byItself(); tapped() }
                    else -> { hand(Feel.Close); speech.stop() }
                }
            }
        }, Alignment.Center,
    ) {
        Canvas(Modifier.fillMaxSize().graphicsLayer { translationX = slide.value; scaleX = press; scaleY = press }) {
            now
            val base = leaf.toPx()
            val off = (-slide.value / 88.dp.toPx()).coerceIn(0f, 1f)
            val fill = lerp(lerp(c.leaf, c.rule, busy * .5f), c.rule, off)
            if (open > 0f) for (k in 2 downTo 1) leaf(center, base * (1 + open * (.05f + loud * .17f) * k), fill.copy(alpha = .30f / k), OnLeaf, bars = 0f)
            leaf(center, base, fill, OnLeaf, when {
                phase == Phase.Writing -> { i -> .25f + .5f * (1 + kotlin.math.sin(now / 110f - i * .9f)) / 2 }
                phase is Phase.Listening -> { i -> bars[i] }
                else -> null
            })
        }
    }
}

/** The words as they are heard. The end is always in view. */
@Composable
fun Live(text: String, type: Type, modifier: Modifier = Modifier) {
    val at = rememberScrollState()
    LaunchedEffect(Unit) { snapshotFlow { at.maxValue }.collect { if (it in 1 until Int.MAX_VALUE) at.animateScrollTo(it) } }
    Box(modifier.verticalScroll(at, enabled = false)) { T(text, type, LocalInk.current.ink) }
}

@Composable
fun kotlinx.coroutines.flow.StateFlow<Phase>.collectAsPhase(): State<Phase> = collectAsState()
