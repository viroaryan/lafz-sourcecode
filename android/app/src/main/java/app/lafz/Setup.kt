package app.lafz

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.*
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlin.math.PI
import kotlin.math.sin

private enum class Page { Hello, Mic, Ways, Enable, Switch, Bubble, Try }

/** Asked before the phone's list of accessibility services opens, here and in the settings. */
const val WHY_BUBBLE = "The bubble is an accessibility service. Lafz uses it to see when a keyboard is open and to type what you say into the text box you are in. It keeps nothing it sees there, and it cannot send anything. If you agree, open Lafz bubble in the list and turn it on."
const val RESTRICTED = "Does Android say “Restricted setting”? Open App info, tap the three dots at the top, and allow it there."
const val STOPPED = "It is turned on, but the phone has stopped it. In the list, turn Lafz bubble off and on again. If it stops again, open App info, then Battery, and let Lafz run without restrictions."

/** The first minutes with the app. Each page asks for one thing and moves on by itself when it is done. */
@Composable
fun Setup(a: MainActivity, first: Boolean, onDone: () -> Unit) {
    val c = LocalInk.current
    val hand = LocalFeel.current
    val r = a.ready
    var page by rememberSaveable { mutableStateOf(if (r.mic && !first) Page.Ways else Page.Hello) }
    val store = a.lafz.store
    var keys by rememberSaveable { mutableStateOf(store.settings.value.keys ?: (!r.bubble || r.on)) }
    var bubble by rememberSaveable { mutableStateOf(r.bubble || store.settings.value.bubble) }
    fun keep() = store.change { it.copy(keys = keys, bubble = bubble) }
    val path = listOfNotNull(Page.Hello, Page.Mic, Page.Ways, Page.Enable.takeIf { keys }, Page.Switch.takeIf { keys }, Page.Bubble.takeIf { bubble }, Page.Try)
    fun met(p: Page) = when (p) { Page.Mic -> r.mic; Page.Enable -> r.on; Page.Switch -> r.chosen; Page.Bubble -> r.bubble; else -> false }
    fun next() { page = path.drop(path.indexOf(page) + 1).firstOrNull { !met(it) } ?: Page.Try }
    LaunchedEffect(r, page) { if (met(page)) { hand(Feel.Done); delay(420); next() } }
    BackHandler(page != Page.Hello) { page = path.getOrElse(path.indexOf(page) - 1) { Page.Hello } }

    Column(Modifier.fillMaxSize().background(c.paper).windowInsetsPadding(WindowInsets.safeDrawing).padding(horizontal = 24.dp)) {
        Row(Modifier.fillMaxWidth().height(60.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            Row(horizontalArrangement = Arrangement.spacedBy(9.dp), verticalAlignment = Alignment.CenterVertically) { Logo(28.dp); T("Lafz", Type.Brand, c.ink) }
            Steps(path.size, path.indexOf(page))
        }
        AnimatedContent(page, Modifier.weight(1f), {
            val on = targetState.ordinal > initialState.ordinal
            (fadeIn(tween(240, 60)) + slideInHorizontally(tween(320, easing = EaseOutCubic)) { if (on) it / 5 else -it / 5 }) togetherWith (fadeOut(tween(110)) + slideOutHorizontally(tween(200)) { if (on) -it / 8 else it / 8 })
        }, label = "page") { p ->
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
                val tall = LocalConfiguration.current.screenHeightDp > 640
                if (p != Page.Ways && p != Page.Try) Box(Modifier.fillMaxWidth().padding(top = 10.dp).height(if (tall) 290.dp else 190.dp).clip(leafy(56.dp, 14.dp)).background(c.tint).clearAndSetSemantics {}, Alignment.Center) {
                    when (p) { Page.Hello -> Hello(); Page.Mic -> Listening(); Page.Enable -> TurnOn(); Page.Switch -> Swap(); else -> Beside() }
                }
                Spacer(Modifier.height(if (p == Page.Ways || p == Page.Try) 14.dp else 28.dp))
                T(when (p) {
                    Page.Hello -> "Say it, and it is written"; Page.Mic -> "Let Lafz hear you"; Page.Ways -> "How do you want to use it?"; Page.Enable -> "Turn on the keyboard"
                    Page.Switch -> "Switch to Lafz"; Page.Bubble -> "Turn on the bubble"; Page.Try -> "Try it"
                }, Type.Display, c.ink, Modifier.semantics { heading() })
                Spacer(Modifier.height(10.dp))
                T(when (p) {
                    Page.Hello -> "Speak Hindi, English or Hinglish in any app. Lafz types it with the right spelling, grammar and marks, and translates it when you want."
                    Page.Mic -> "The microphone is on only while the leaf is moving. Lafz has no internet access, so your voice cannot leave this phone."
                    Page.Ways -> "Choose one, or both. You can change this later."
                    Page.Enable -> "In the list that opens, turn on Lafz. Android shows the same warning for every keyboard you add."
                    Page.Switch -> "Choose Lafz in the list. Hold its globe key whenever you want your old keyboard back."
                    Page.Bubble -> if (r.stuck) STOPPED else WHY_BUBBLE
                    Page.Try -> if (r.chosen) "Tap the leaf, say something, and tap it again. Or just type." else "Tap the box. When your keyboard opens, tap the leaf beside it and talk."
                }, Type.Lead, c.soft)
                if (p == Page.Ways) {
                    Spacer(Modifier.height(22.dp))
                    Way("Keyboard", "Type and talk on one keyboard, in every language you use.", keys, { keys = !keys }) { Board() }
                    Spacer(Modifier.height(14.dp))
                    Way("Floating bubble", "Keep your own keyboard. A leaf floats beside it to talk to.", bubble, { bubble = !bubble }) { Beside(true) }
                    Spacer(Modifier.height(16.dp))
                }
                if (p == Page.Bubble) {
                    if (!r.stuck) T(RESTRICTED, Type.Small, c.soft, Modifier.padding(top = 14.dp))
                    Quiet("Open App info", Modifier.offset(x = (-12).dp), c.accent) { a.about() }
                }
                if (p == Page.Try) { Spacer(Modifier.height(20.dp)); TryBox() }
            }
        }
        val go = when (page) { Page.Hello -> "Set up Lafz"; Page.Mic -> "Allow the microphone"; Page.Ways -> "Continue"; Page.Enable -> "Open keyboard settings"; Page.Switch -> "Choose keyboard"; Page.Bubble -> "Agree and open settings"; Page.Try -> "Finish" }
        Go(go, Modifier.fillMaxWidth().padding(top = 12.dp), enabled = page != Page.Ways || keys || bubble) {
            when (page) {
                Page.Hello -> next()
                Page.Ways -> { keep(); next() }
                Page.Mic -> a.allowMic(); Page.Enable -> a.turnOn(); Page.Switch -> a.choose(); Page.Bubble -> a.turnOnBubble()
                Page.Try -> onDone()
            }
        }
        Box(Modifier.fillMaxWidth().height(56.dp), Alignment.Center) {
            if (page == Page.Enable || page == Page.Switch || page == Page.Bubble) Quiet("Do this later", color = c.soft) { page = Page.Try }
        }
    }
}

/** A small leaf for each step; they grow in as the steps are done. */
@Composable
private fun Steps(n: Int, at: Int) {
    val c = LocalInk.current
    val t by animateFloatAsState(at.toFloat(), spring(.7f, 260f), label = "steps")
    Canvas(Modifier.size((n * 17).dp, 18.dp).semantics { contentDescription = "Step ${at + 1} of $n" }) {
        for (i in 0 until n) {
            val on = (t - i + 1).coerceIn(0f, 1f)
            leaf(Offset((i * 17 + 8.5f).dp.toPx(), center.y), (9 + 6 * on).dp.toPx(), if (on > .5f) c.accent else c.rule, c.paper, bars = 0f)
        }
    }
}

/** One of the two ways to use Lafz. */
@Composable
private fun Way(title: String, text: String, on: Boolean, onFlip: () -> Unit, art: @Composable () -> Unit) {
    val c = LocalInk.current
    val edge by androidx.compose.animation.animateColorAsState(if (on) c.accent else c.rule, label = "edge")
    val shape = leafy(30.dp, 9.dp)
    Column(Modifier.press(role = Role.Checkbox, onClick = onFlip).semantics { stateDescription = if (on) "Chosen" else "Not chosen" }.fillMaxWidth().clip(shape).background(c.sheet).border(if (on) 2.dp else 1.dp, edge, shape)) {
        Box(Modifier.fillMaxWidth().height(128.dp).clipToBounds().background(c.tint).clearAndSetSemantics {}, Alignment.BottomCenter) { art() }
        Row(Modifier.padding(18.dp, 14.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) { T(title, Type.Head, c.ink); T(text, Type.Small, c.soft) }
            Box(Modifier.size(28.dp).clip(CircleShape).background(if (on) c.leaf else c.wash), Alignment.Center) { if (on) Icon(Mark.Check, OnLeaf, 18.dp, 2.6f) }
        }
    }
}

// ---- pictures

/** Seconds since the picture came up, for what moves in it. */
@Composable
private fun time(): State<Float> {
    val still = stillness()
    return produceState(0f) { if (still) { value = 100f; return@produceState }; val t0 = withFrameNanos { it }; while (true) withFrameNanos { value = (it - t0) / 1e9f } }
}
/** Something like a voice: words, and breaths between them. */
private fun voice(t: Float, i: Int): Float {
    val x = t * 1.9f + i * .23f
    return ((.55f + .45f * sin(x * 3.1f)) * (.6f + .4f * sin(x * 5.7f + i)) * (.35f + .65f * (.5f + .5f * sin(t * 1.3f)))).coerceIn(.04f, 1f)
}

/** The app in one picture: the leaf hears, and the words come out in three ways of writing. */
@Composable
private fun Hello() {
    val c = LocalInk.current
    val t by time()
    val said = listOf("Kal subah 10 baje milte hain.", "कल सुबह 10 बजे मिलते हैं।", "Let’s meet tomorrow at 10.")
    Column(Modifier.fillMaxSize().padding(22.dp, 18.dp), Arrangement.SpaceEvenly, Alignment.CenterHorizontally) {
        Canvas(Modifier.weight(1f).aspectRatio(1f)) { leaf(center, size.width * .92f, c.leaf, OnLeaf, { voice(t, it) }) }
        val k = (t / 3.6f).toInt() % 3; val s = said[k]
        val n = if (stillness()) s.length else (((t % 3.6f) - .5f) * 26).toInt().coerceIn(0, s.length)
        Box(Modifier.fillMaxWidth().clip(leafy(22.dp)).background(c.sheet).padding(20.dp, 14.dp).heightIn(min = 28.dp)) { T(s.take(n) + if (n < s.length) "|" else "", Type.Head, c.ink, lines = 1) }
    }
}
@Composable
private fun Listening() {
    val c = LocalInk.current
    val t by time()
    Canvas(Modifier.fillMaxSize()) {
        val s = size.height * .5f; val v = (voice(t, 0) + voice(t, 2)) / 2
        for (k in 3 downTo 1) leaf(center, s * (1 + k * (.16f + .1f * v)), c.leaf.copy(alpha = .34f / k), OnLeaf, bars = 0f)
        leaf(center, s, c.leaf, OnLeaf, { voice(t, it) })
    }
}
/** The row to look for in the phone's settings, being turned on. */
@Composable
private fun TurnOn() {
    val c = LocalInk.current
    val t by time()
    val on = t % 3.2f > 1.3f
    Column(Modifier.padding(horizontal = 24.dp), Arrangement.spacedBy(10.dp)) {
        for ((name, mine) in listOf("Your keyboard" to false, "Lafz" to true)) Row(Modifier.fillMaxWidth().graphicsLayer { alpha = if (mine) 1f else .55f }.clip(leafy(20.dp)).background(c.sheet).padding(16.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            if (mine) Logo(30.dp) else Icon(Mark.Keys, c.soft, 28.dp)
            T(name, Type.Strong, c.ink, Modifier.weight(1f)); Flip(!mine || on)
        }
    }
}
@Composable
private fun Swap() {
    val c = LocalInk.current
    val t by time()
    val on = t % 3.2f > 1.3f
    Column(Modifier.padding(horizontal = 24.dp).clip(leafy(26.dp)).background(c.sheet).padding(vertical = 8.dp)) {
        for ((name, mine) in listOf("Your keyboard" to false, "Lafz" to true)) Row(Modifier.fillMaxWidth().padding(20.dp, 14.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
            Box(Modifier.size(24.dp).border(2.dp, if (mine == on) c.accent else c.rule, CircleShape), Alignment.Center) { if (mine == on) Box(Modifier.size(12.dp).clip(CircleShape).background(c.accent)) }
            T(name, if (mine == on) Type.Strong else Type.Body, c.ink, Modifier.weight(1f)); if (mine) Logo(26.dp)
        }
    }
}
private fun DrawScope.keyboard(c: Ink, top: Float, left: Float, w: Float, h: Float, mine: Boolean) {
    drawRoundRect(c.board, Offset(left, top), Size(w, h + 30.dp.toPx()), CornerRadius(12.dp.toPx()))
    val g = 3.dp.toPx(); val head = if (mine) h * .24f else 0f; val rh = (h - head - g) / 4
    val rows = listOf(10f to 0f, 9f to .5f, 7f to 1.5f)
    val u = (w - g) / 10
    rows.forEachIndexed { i, (n, off) -> for (k in 0 until n.toInt()) drawRoundRect(c.key, Offset(left + g + (off + k) * u, top + head + g + i * rh), Size(u - g, rh - g), CornerRadius(3.dp.toPx())) }
    val y = top + head + g + 3 * rh
    drawRoundRect(c.fn, Offset(left + g, y), Size(2 * u - g, rh - g), CornerRadius(3.dp.toPx()))
    drawRoundRect(c.key, Offset(left + g + 2 * u, y), Size(6 * u - g, rh - g), CornerRadius(3.dp.toPx()))
    drawRoundRect(if (mine) c.leaf else c.fn, Offset(left + g + 8 * u, y), Size(2 * u - g, rh - g), CornerRadius(3.dp.toPx()))
}
@Composable
private fun Board() {
    val c = LocalInk.current
    val t by time()
    Canvas(Modifier.fillMaxSize()) {
        val w = minOf(size.width * .74f, 300.dp.toPx()); val x = (size.width - w) / 2; val top = 18.dp.toPx()
        keyboard(c, top, x, w, size.height - top + 4.dp.toPx(), true)
        for (i in 0..2) drawLine(c.rule, Offset(x + w * (.12f + i * .25f), top + 14.dp.toPx()), Offset(x + w * (.25f + i * .25f), top + 14.dp.toPx()), 4.dp.toPx(), androidx.compose.ui.graphics.StrokeCap.Round)
        leaf(Offset(x + w - 20.dp.toPx(), top + 14.dp.toPx()), 25.dp.toPx(), c.leaf, OnLeaf, { voice(t, it) })
    }
}
/** The bubble beside a keyboard that is not ours. */
@Composable
private fun Beside(small: Boolean = false) {
    val c = LocalInk.current
    val t by time()
    Canvas(Modifier.fillMaxSize()) {
        val w = minOf(size.width * .74f, 300.dp.toPx()); val x = (size.width - w) / 2; val h = size.height * if (small) .56f else .46f
        val top = size.height - h
        val by = top - (if (small) 34 else 74).dp.toPx(); val bh = (if (small) 24 else 46).dp.toPx()
        drawRoundRect(c.sheet, Offset(x, by), Size(w * .74f, bh), CornerRadius(12.dp.toPx()))
        // the words appear while the leaf listens
        val far = ((t % 4f) / 2.4f).coerceIn(0f, 1f)
        drawLine(c.accent, Offset(x + 14.dp.toPx(), by + bh / 2), Offset(x + 14.dp.toPx() + (w * .74f - 28.dp.toPx()) * far, by + bh / 2), 4.dp.toPx(), androidx.compose.ui.graphics.StrokeCap.Round)
        keyboard(c, top, x, w, h, false)
        val s = (if (small) 46 else 72).dp.toPx(); val at = Offset(x + w - s * .32f, top - s * (if (small) .42f else .72f))
        drawCircle(c.ink.copy(alpha = .10f), s * .54f, at + Offset(0f, 3.dp.toPx())); drawCircle(c.sheet, s * .5f, at)
        leaf(at, s * .72f, c.leaf, OnLeaf, { voice(t, it) * if (far < 1f) 1f else .1f })
    }
}

@Composable
private fun TryBox() {
    val c = LocalInk.current
    var text by rememberSaveable { mutableStateOf("") }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { delay(500); runCatching { focus.requestFocus() } }
    BasicTextField(text, { text = it }, Modifier.fillMaxWidth().focusRequester(focus).semantics { contentDescription = "Try it here" }, textStyle = Type.Lead.style(c.text), cursorBrush = SolidColor(c.accent), minLines = 4, maxLines = 8,
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences)) { inner ->
        Box(Modifier.clip(leafy(28.dp, 8.dp)).background(c.sheet).border(1.5.dp, c.leaf, leafy(28.dp, 8.dp)).padding(20.dp, 16.dp)) {
            if (text.isEmpty()) T("Try: “kal shaam ko paanch baje call karna”", Type.Lead, c.soft)
            inner()
        }
    }
}
