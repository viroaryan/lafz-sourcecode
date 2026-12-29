package app.lafz

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.setProgress
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.clickable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Light green on cream, the ink a deep leaf green. [board] is the ground under the keys, [fn] the keys that do not type. */
@Immutable
class Ink(
    val dark: Boolean, val paper: Color, val wash: Color, val sheet: Color, val leaf: Color, val tint: Color, val ink: Color, val text: Color, val soft: Color,
    val accent: Color, val rule: Color, val board: Color, val key: Color, val fn: Color, val edge: Color, val clay: Color,
)
val Cream = Ink(
    false, Color(0xFFFBF7EA), Color(0xFFF3EDDA), Color(0xFFFFFDF6), Color(0xFFBFDD9C), Color(0xFFE5F1D3), Color(0xFF21402B), Color(0xFF24392B), Color(0xFF5F6D59),
    Color(0xFF3E7B4F), Color(0xFFE2DBC5), Color(0xFFF1EBD9), Color(0xFFFFFDF6), Color(0xFFDDEBC8), Color(0xFFD5CDB4), Color(0xFFAC4A28),
)
val Forest = Ink(
    true, Color(0xFF15221B), Color(0xFF1D2D24), Color(0xFF22352A), Color(0xFF9CC77A), Color(0xFF26392D), Color(0xFFDCEDC6), Color(0xFFEEF2E2), Color(0xFFA6B6A0),
    Color(0xFFA9D388), Color(0xFF35493C), Color(0xFF111C16), Color(0xFF2A3E32), Color(0xFF1D2D24), Color(0xFF0A120D), Color(0xFFEDA283),
)
/** What is written on [Ink.leaf], in either theme. */
val OnLeaf = Color(0xFF1C3826)
val LocalInk = staticCompositionLocalOf { Cream }
val LocalFeel = staticCompositionLocalOf<(Feel) -> Unit> { {} }

@Composable
fun inkOf(t: Theme) = if (t == Theme.Dark || t == Theme.System && isSystemInDarkTheme()) Forest else Cream

@Composable
fun Look(app: Lafz, content: @Composable () -> Unit) {
    val s by app.store.settings.collectAsState()
    CompositionLocalProvider(LocalInk provides inkOf(s.theme), LocalFeel provides app.haptics::play, content = content)
}

/** The outline of a leaf, for anything with corners: two of them round, two almost pointed. */
fun leafy(round: Dp, point: Dp = round * .3f) = RoundedCornerShape(topStart = round, topEnd = point, bottomEnd = round, bottomStart = point)

@OptIn(ExperimentalTextApi::class)
private fun anek(weight: Int, width: Float) = FontFamily(Font(R.font.anek, FontWeight(weight), variationSettings = FontVariation.Settings(FontVariation.weight(weight), FontVariation.width(width))))
@OptIn(ExperimentalTextApi::class)
private fun eczar(weight: Int) = FontFamily(Font(R.font.eczar, FontWeight(weight), variationSettings = FontVariation.Settings(FontVariation.weight(weight))))
private val body = anek(420, 100f)
private val strong = anek(620, 100f)

enum class Type(val font: FontFamily, val size: Int, val line: Int) {
    Display(eczar(500), 38, 43), Title(eczar(500), 31, 37), Head(eczar(560), 21, 27), Lead(body, 18, 26), Body(body, 17, 25), Strong(strong, 17, 24), Small(body, 15, 21), Tiny(body, 13, 17), Brand(eczar(600), 25, 30);
    fun style(color: Color, align: TextAlign = TextAlign.Start) = TextStyle(
        color, size.sp, fontFamily = font, lineHeight = line.sp, textAlign = align,
        // Anek leaves room above for matras; without them its letters look too high in a button
        baselineShift = if (font === body || font === strong) androidx.compose.ui.text.style.BaselineShift(-.07f) else null,
        lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
    )
}

@Composable
fun T(text: String, type: Type = Type.Body, color: Color = LocalInk.current.text, modifier: Modifier = Modifier, align: TextAlign = TextAlign.Start, lines: Int = Int.MAX_VALUE) =
    BasicText(text, modifier, type.style(color, align), overflow = TextOverflow.Ellipsis, maxLines = lines)

/** Presses down a little under the finger, and says so to the hand. */
@Composable
fun Modifier.press(label: String? = null, feel: Feel = Feel.Key, role: Role = Role.Button, enabled: Boolean = true, onClick: () -> Unit): Modifier {
    val src = remember { MutableInteractionSource() }
    val down by src.collectIsPressedAsState()
    val scale by animateFloatAsState(if (down) .95f else 1f, spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessMedium), label = "press")
    val hand = LocalFeel.current
    return graphicsLayer { scaleX = scale; scaleY = scale }
        .clickable(src, null, enabled, role = role) { hand(feel); onClick() }
        .then(if (label != null) Modifier.semantics { contentDescription = label } else Modifier)
}

/** The main button: a light green leaf that sinks into its own shadow when pressed. */
@Composable
fun Go(text: String, modifier: Modifier = Modifier, icon: Mark? = null, enabled: Boolean = true, onClick: () -> Unit) {
    val c = LocalInk.current
    val hand = LocalFeel.current
    val src = remember { MutableInteractionSource() }
    val down by src.collectIsPressedAsState()
    val sink by animateFloatAsState(if (down) 1f else 0f, spring(.7f, 900f), label = "sink")
    val shape = leafy(22.dp)
    Box(modifier.graphicsLayer { alpha = if (enabled) 1f else .45f }.clickable(src, null, enabled, role = Role.Button) { hand(Feel.Key); onClick() }) {
        Box(Modifier.matchParentSize().padding(top = 4.dp).clip(shape).background(if (c.dark) Color(0xFF5E8A45) else Color(0xFF8DB56A)))
        Row(Modifier.fillMaxWidth().padding(bottom = 4.dp).graphicsLayer { translationY = sink * 3.dp.toPx() }.clip(shape).background(c.leaf).heightIn(min = 54.dp).padding(horizontal = 22.dp, vertical = 12.dp), Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) {
            if (icon != null) Icon(icon, OnLeaf, 22.dp)
            T(text, Type.Strong, OnLeaf, align = TextAlign.Center)
        }
    }
}

@Composable
fun Quiet(text: String, modifier: Modifier = Modifier, color: Color = LocalInk.current.ink, onClick: () -> Unit) =
    Box(modifier.press(onClick = onClick).heightIn(min = 48.dp).padding(horizontal = 12.dp), Alignment.Center) { T(text, Type.Strong, color) }

@Composable
fun Field(value: String, onValue: (String) -> Unit, label: String, hint: String, modifier: Modifier = Modifier, min: Int = 1, caps: KeyboardCapitalization = KeyboardCapitalization.None) {
    val c = LocalInk.current
    var focused by remember { mutableStateOf(false) }
    val edge by animateColorAsState(if (focused) c.accent else c.rule, label = "edge")
    Column(modifier, Arrangement.spacedBy(6.dp)) {
        T(label, Type.Strong)
        BasicTextField(value, onValue, Modifier.fillMaxWidth().semantics { contentDescription = label }.onFocus { focused = it }, textStyle = Type.Lead.style(c.text), cursorBrush = SolidColor(c.accent), minLines = min, maxLines = 6, singleLine = min == 1,
            keyboardOptions = KeyboardOptions(capitalization = caps)) { inner ->
            Box(Modifier.clip(RoundedCornerShape(14.dp)).background(c.sheet).border(1.5.dp, edge, RoundedCornerShape(14.dp)).padding(16.dp, 13.dp)) {
                if (value.isEmpty()) T(hint, Type.Lead, c.soft)
                inner()
            }
        }
    }
}

/** A choice of a few, side by side; the chosen one lies on a raised tile that slides. */
@Composable
fun <V> Choose(options: List<Pair<V, String>>, chosen: V, modifier: Modifier = Modifier, feel: Feel? = Feel.Key, onPick: (V) -> Unit) {
    val c = LocalInk.current
    val hand = LocalFeel.current
    val at by animateFloatAsState(options.indexOfFirst { it.first == chosen }.coerceAtLeast(0).toFloat(), spring(.8f, 500f), label = "tile")
    BoxWithConstraints(modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(c.wash).padding(4.dp)) {
        val w: Dp = maxWidth / options.size
        Box(Modifier.offset { androidx.compose.ui.unit.IntOffset((w.toPx() * at).toInt(), 0) }.width(w).height(44.dp).clip(RoundedCornerShape(11.dp)).background(if (c.dark) c.rule else c.sheet))
        Row {
            for ((v, name) in options) Box(Modifier.width(w).height(44.dp).selectable(v == chosen, remember { MutableInteractionSource() }, null, role = Role.RadioButton) { if (feel != null) hand(feel); onPick(v) }, Alignment.Center) {
                T(name, if (v == chosen) Type.Strong else Type.Body, if (v == chosen) c.ink else c.soft, lines = 1)
            }
        }
    }
}

@Composable
fun Flip(on: Boolean) {
    val c = LocalInk.current
    val x by animateFloatAsState(if (on) 1f else 0f, spring(.65f, 600f), label = "flip")
    val back by animateColorAsState(if (on) c.leaf else c.rule, label = "back")
    Box(Modifier.size(54.dp, 32.dp).clip(RoundedCornerShape(16.dp)).background(back).padding(4.dp)) {
        Box(Modifier.graphicsLayer { translationX = x * 22.dp.toPx() }.size(24.dp).clip(RoundedCornerShape(12.dp)).background(if (on) OnLeaf else c.sheet))
    }
}

/** A value on a line, set by sliding. */
@Composable
fun Slide(value: Float, label: String, onValue: (Float) -> Unit) {
    val c = LocalInk.current
    val hand = LocalFeel.current
    val now by rememberUpdatedState(value)
    val set by rememberUpdatedState(onValue)
    Canvas(Modifier.fillMaxWidth().height(44.dp).semantics {
        contentDescription = label
        progressBarRangeInfo = ProgressBarRangeInfo(now, 0f..1f, 9)
        setProgress { set(it.coerceIn(0f, 1f)); true }
    }.pointerInput(Unit) {
        val r = 14.dp.toPx()
        fun at(x: Float) { val v = ((x - r) / (size.width - 2 * r)).coerceIn(0f, 1f); if ((v * 10).toInt() != (now * 10).toInt()) hand(Feel.Step); set(v) }
        awaitEachGesture {
            val f = awaitFirstDown(); f.consume(); at(f.position.x)
            while (true) { val e = awaitPointerEvent().changes.firstOrNull { it.id == f.id } ?: break; if (!e.pressed) break; e.consume(); at(e.position.x) }
        }
    }) {
        val r = 14.dp.toPx(); val x = r + now * (size.width - 2 * r); val y = size.height / 2
        drawLine(c.rule, Offset(r, y), Offset(size.width - r, y), 6.dp.toPx(), StrokeCap.Round)
        drawLine(c.leaf, Offset(r, y), Offset(x, y), 6.dp.toPx(), StrokeCap.Round)
        drawCircle(c.accent, r, Offset(x, y)); drawCircle(c.sheet, r * .4f, Offset(x, y))
    }
}

@Composable
fun Rule() = Box(Modifier.fillMaxWidth().height(1.dp).background(LocalInk.current.rule))
