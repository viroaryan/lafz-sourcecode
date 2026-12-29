package app.lafz

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

fun Modifier.onFocus(f: (Boolean) -> Unit) = onFocusChanged { f(it.isFocused) }

/** Icons drawn with one round pen on a 24 by 24 grid. Some outlines are from Lucide (ISC licence). */
enum class Mark(val d: String) {
    Mic("M12 3a3 3 0 0 1 3 3v5.500a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zM5.500 11.500a6.500 6.500 0 0 0 13 0M12 18v3"),
    Globe("M12 3.500a8.500 8.500 0 1 0 0 17a8.500 8.500 0 1 0 0-17zM3.500 12h17M12 3.500c5 5 5 12 0 17M12 3.500c-5 5-5 12 0 17"),
    Back("M9 5.500h10a1.500 1.500 0 0 1 1.500 1.500v10a1.500 1.500 0 0 1-1.500 1.500h-10l-6-6.500zM11.500 9.500l5 5M16.500 9.500l-5 5"),
    Enter("M19.500 5.500v5a3 3 0 0 1-3 3h-11.500M9 9.500l-4.500 4l4.500 4"),
    Check("M5 12.500l4.500 4.500l9.500-10"),
    Close("M6.500 6.500l11 11M17.500 6.500l-11 11"),
    Undo("M8.500 5l-4.500 4.500l4.500 4.500M4.500 9.500h9.500a5 5 0 0 1 0 10h-4"),
    Shift("M12 4l7.500 8.200h-4v6.800h-7v-6.800h-4z"),
    Smile("M12 3.500a8.500 8.500 0 1 0 0 17a8.500 8.500 0 1 0 0-17zM8.200 14s1.300 2 3.800 2 3.800-2 3.800-2M9.200 9.500v.2M14.800 9.500v.2"),
    Keys("M4.500 6h15a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2zM6.500 10v.1M10.200 10v.1M13.800 10v.1M17.500 10v.1M8.500 14h7"),
    Translate("M5 8l6 6M4 14l6-6l2-3M2 5h12M7 2h1M22 22l-5-10l-5 10M14 18h6"),
    Fix("M21.600 3.600l-1.200-1.200a1.200 1.200 0 0 0-1.700 0L2.400 18.600a1.200 1.200 0 0 0 0 1.700l1.300 1.300a1.200 1.200 0 0 0 1.700 0L21.600 5.400a1.200 1.200 0 0 0 0-1.800M14 7l3 3M5 6v4M19 14v4M7 8H3M21 16h-4"),
    Paste("M15 2.500H9a1 1 0 0 0-1 1v2a1 1 0 0 0 1 1h6a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1zM8 4.500H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-13a2 2 0 0 0-2-2h-2"),
    Copy("M10 8h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2zM5 16a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2"),
    All("M4 7V5.500A1.500 1.500 0 0 1 5.500 4H7M17 4h1.500A1.500 1.500 0 0 1 20 5.500V7M20 17v1.500a1.500 1.500 0 0 1-1.500 1.500H17M7 20H5.500A1.500 1.500 0 0 1 4 18.500V17M8 9.500h8M8 14.500h5"),
    Gear("M4 7.500h8.500M17.500 7.500H20M15 5a2.500 2.500 0 1 0 0 5a2.500 2.500 0 1 0 0-5zM4 16.500h2.500M11.500 16.500H20M9 14a2.500 2.500 0 1 0 0 5a2.500 2.500 0 1 0 0-5z"),
    Home("M4 11l8-7l8 7v8a1.500 1.500 0 0 1-1.500 1.500h-13A1.500 1.500 0 0 1 4 19zM9.500 20.500v-6h5v6"),
    Book("M12 6.500c-2-1.500-5-2-8.500-2v13c3.500 0 6.500 .5 8.500 2c2-1.500 5-2 8.500-2v-13c-3.500 0-6.500 .5-8.500 2zM12 6.500v13"),
    Tone("M5.500 4.500h13a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-7l-5 4v-4h-1a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2zM8 8.800h8M8 12.200h4.500"),
    More("M9 5.500l6.500 6.500l-6.500 6.500"),
    Less("M15 5.500l-6.500 6.500l6.500 6.500"),
    Grid("M5 5h5v5h-5zM14 5h5v5h-5zM5 14h5v5h-5zM14 14h5v5h-5z"),
    Send("M4 11.500l16-7.500l-6 16.500l-3-6.500zM11 14l9-10"),
    Search("M10.500 4a6.500 6.500 0 1 0 0 13a6.500 6.500 0 1 0 0-13zM15.500 15.500l5 5"),
    Next("M4 12h16M13.500 5.500l6.500 6.500l-6.500 6.500");
    val path: Path by lazy { PathParser().parsePathString(d).toPath() }
}

fun DrawScope.mark(m: Mark, color: Color, at: Offset, side: Float, pen: Float = 1.8f) = translate(at.x - side / 2, at.y - side / 2) {
    scale(side / 24f, Offset.Zero) { drawPath(m.path, color, style = Stroke(pen, cap = StrokeCap.Round, join = StrokeJoin.Round)) }
}

@Composable
fun Icon(m: Mark, color: Color, size: Dp = 24.dp, pen: Float = 1.8f) =
    Canvas(Modifier.size(size)) { mark(m, color, center, this.size.width, pen) }

/** The mark of the app, on a 48 by 48 grid: a leaf that is a speech bubble, with a voice in it. Keep res/drawable/icon_*.xml the same. */
object LeafArt {
    const val OUTLINE = "M9.500 43.300C6.900 43.300 5.200 41.700 4.900 39C3 20 16.500 5 39 4.800C41.800 4.800 43.200 6.300 43.200 9C43.200 31 29.500 44.700 9.500 43.300z"
    val path: Path by lazy { PathParser().parsePathString(OUTLINE).toPath() }
    /** x, middle and half height of each bar at rest. */
    val bars = listOf(floatArrayOf(15f, 30.500f, 2.600f), floatArrayOf(21.700f, 26.500f, 6.700f), floatArrayOf(28.400f, 21.500f, 7.600f), floatArrayOf(35.100f, 16.500f, 3.300f))
}

/** [voice]: loudness 0 to 1 for each of the four bars, or null for the logo at rest. */
fun DrawScope.leaf(at: Offset, side: Float, fill: Color, bar: Color, voice: ((Int) -> Float)? = null, bars: Float = 1f) = translate(at.x - side / 2, at.y - side / 2) {
    scale(side / 48f, Offset.Zero) {
        drawPath(LeafArt.path, fill)
        if (bars > 0f) LeafArt.bars.forEachIndexed { i, b ->
            val h = (if (voice == null) b[2] else 1.4f + voice(i) * (b[2] + 2.8f)) * bars
            drawLine(bar.copy(alpha = bar.alpha * bars.coerceIn(0f, 1f)), Offset(b[0], b[1] - h), Offset(b[0], b[1] + h), 3.500f, StrokeCap.Round)
        }
    }
}

@Composable
fun Logo(size: Dp = 32.dp, fill: Color = LocalInk.current.leaf, bar: Color = OnLeaf) = Canvas(Modifier.size(size)) { leaf(center, this.size.width, fill, bar) }
