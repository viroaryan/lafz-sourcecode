package app.lafz

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.os.Bundle
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityEvent
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.toArgb
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.customview.widget.ExploreByTouchHelper
import kotlin.math.abs
import kotlin.math.hypot

/** What the keys do; the keyboard answers. */
interface Hands {
    fun char(s: String)
    fun erase(words: Boolean)
    fun press(k: Kind, long: Boolean)
    /** The space bar slides the cursor. True when it moved. */
    fun step(right: Boolean): Boolean
    /** A word was drawn over the letters: x, y, x, y… in key widths. */
    fun glide(path: FloatArray)
    fun feel(f: Feel)
}

/**
 * The keys, drawn and felt by hand: it must keep up with two thumbs. It lies over the whole keyboard so that the
 * balloons of the top row have room, and lets touches above the keys through to what is there.
 */
@SuppressLint("ViewConstructor")
class KeysView(ctx: Context, private val hands: Hands) : View(ctx) {
    class Look(val rows: List<List<Cap>>, val ink: Ink, val shift: Shift, val action: Mark?, val top: Float, val bottom: Float, val glide: Boolean, val popups: Boolean)
    private class Key(val cap: Cap, val box: RectF, val row: Int)
    private class Finger(val id: Int, var key: Key?, val x: Float, val y: Float, val at: Long) {
        var alts: List<String>? = null; var pick = 0; var altBox = RectF()
        var dx = 0f; var slid = false; var used = false
        var path: ArrayList<Float>? = null; val trail = ArrayList<Float>()
        var lastX = x; var lastY = y
    }

    private val d = resources.displayMetrics.density
    private var look: Look? = null
    private var keys: List<Key> = emptyList()
    private val fingers = ArrayList<Finger>()
    private val face: Typeface = resources.getFont(R.font.anek)
    private fun pen(size: Float, weight: Int) = Paint(Paint.ANTI_ALIAS_FLAG).apply { typeface = face; textSize = size * d; textAlign = Paint.Align.CENTER; fontVariationSettings = "'wght' $weight, 'wdth' 100" }
    private val big = pen(24f, 430); private val mid = pen(17f, 520); private val small = pen(12f, 480); private val huge = pen(31f, 430)
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND }
    private val icons = HashMap<Mark, Path>()
    private val leaf = Path(); private val r = RectF()
    /** The trail of a glide fades after the finger is gone. */
    private var ghost: List<Float>? = null; private var ghostAt = 0L

    fun show(l: Look) { val same = look?.rows === l.rows && look?.top == l.top && look?.bottom == l.bottom; look = l; if (!same) place(); invalidate() }
    override fun onSizeChanged(w: Int, h: Int, ow: Int, oh: Int) = place()

    private fun place() {
        val l = look ?: return
        if (width == 0) return
        val side = 3f * d; val across = width - 2 * side
        val high = (height - l.top - l.bottom) / l.rows.size
        val old = keys
        keys = l.rows.flatMapIndexed { i, row ->
            val units = maxOf(row.sumOf { it.w.toDouble() }.toFloat() + row.sumOf { it.gap.toDouble() }.toFloat() * 2, 0.1f)
            var x = side; val u = across / units
            row.map { c -> x += c.gap * u; val b = RectF(x, l.top + i * high, x + c.w * u, l.top + (i + 1) * high); x += c.w * u; Key(c, b, i) }
        }
        // a finger that rests while the page changes under it keeps its place, not its letter
        for (f in fingers) f.key = f.key?.let { k -> keys.getOrNull(old.indexOf(k))?.takeIf { it.cap.kind == k.cap.kind } }
        touch.invalidateRoot()
    }

    // ---- drawing

    override fun onDraw(c: Canvas) {
        val l = look ?: return
        val ink = l.ink
        val gx = 2.6f * d; val gy = 4.2f * d
        val gliding = fingers.any { it.path != null }
        for (k in keys) {
            val cap = k.cap
            r.set(k.box); r.inset(gx, gy)
            val down = fingers.any { it.key === k && it.path == null }
            val main = cap.kind == Kind.Enter
            val on = cap.kind == Kind.Shift && l.shift != Shift.Off && cap.text.isEmpty()
            val base = when { main -> ink.leaf; on -> ink.tint; cap.kind == Kind.Char || cap.kind == Kind.Space -> ink.key; else -> ink.fn }
            fill.color = (if (main) if (ink.dark) DEEP_DARK else DEEP else ink.edge.toArgb())
            // each key stands on a thin shadow of its own, and sinks into it
            r.offset(0f, 1.6f * d); shape(c, main); r.offset(0f, if (down) -.4f * d else -1.6f * d)
            fill.color = if (down) mix(base.toArgb(), ink.accent.toArgb(), .22f) else base.toArgb()
            shape(c, main)
            val x = r.centerX(); val y = r.centerY(); val tone = ink.ink.toArgb()
            when (cap.kind) {
                Kind.Char -> {
                    if (cap.hint.isNotEmpty() && !gliding) { small.color = ink.soft.toArgb(); c.drawText(cap.hint, r.right - 8 * d, r.top + 13.5f * d, small) }
                    word(c, cap.text, x, y + if (cap.hint.isNotEmpty()) 1.5f * d else 0f, big, tone, r.width())
                }
                Kind.Space -> if (cap.text.isEmpty()) { line.color = tone; line.strokeWidth = 2 * d; c.drawLine(x - 9 * d, y + 3 * d, x + 9 * d, y + 3 * d, line) } else { small.textSize = 14 * d; word(c, cap.text, x, y, small, ink.soft.toArgb(), r.width()); small.textSize = 12 * d }
                Kind.Shift -> if (cap.text.isNotEmpty()) word(c, cap.text, x, y, mid, tone, r.width()) else {
                    icon(c, Mark.Shift, x, y - if (l.shift == Shift.Lock) 1.5f * d else 0f, tone, l.shift != Shift.Off)
                    if (l.shift == Shift.Lock) { line.strokeWidth = 2 * d; c.drawLine(x - 5 * d, y + 12 * d, x + 5 * d, y + 12 * d, line) }
                }
                Kind.Erase -> icon(c, Mark.Back, x, y, tone)
                Kind.Globe -> icon(c, Mark.Globe, x, y, tone)
                Kind.Enter -> icon(c, l.action ?: Mark.Enter, x, y, ON_LEAF)
                Kind.Pages, Kind.Lang -> word(c, cap.text, x, y, mid, tone, r.width())
            }
        }
        trail(c, ink)
        for (f in fingers) f.key?.let { k -> if (f.path == null) { if (f.alts != null) alternatives(c, f, ink) else if (l.popups && k.cap.kind == Kind.Char && !f.used) balloon(c, k, ink) } }
    }
    private fun shape(c: Canvas, main: Boolean) {
        val o = 10 * d
        if (!main) return c.drawRoundRect(r, o, o, fill)
        val a = 17 * d; val b = 5 * d
        leaf.rewind(); leaf.addRoundRect(r, floatArrayOf(a, a, b, b, a, a, b, b), Path.Direction.CW); c.drawPath(leaf, fill)
    }
    private fun word(c: Canvas, s: String, x: Float, y: Float, p: Paint, color: Int, room: Float) {
        p.color = color
        val size = p.textSize; val w = p.measureText(s)
        if (w > room - 6 * d) p.textSize = size * (room - 6 * d) / w
        c.drawText(DOTTED[s] ?: s, x, y - (p.ascent() + p.descent()) / 2 + 1.5f * d, p)
        p.textSize = size
    }
    private fun icon(c: Canvas, m: Mark, x: Float, y: Float, color: Int, solid: Boolean = false) {
        val p = icons.getOrPut(m) { m.path.asAndroidPath() }
        val s = 23 * d / 24
        c.save(); c.translate(x - 12 * s, y - 12 * s); c.scale(s, s)
        line.color = color; line.strokeWidth = 1.8f
        if (solid) { line.style = Paint.Style.FILL_AND_STROKE; c.drawPath(p, line); line.style = Paint.Style.STROKE } else c.drawPath(p, line)
        c.restore()
    }
    /** The letter under the finger, big enough to be seen beside it. */
    private fun balloon(c: Canvas, k: Key, ink: Ink) {
        val w = maxOf(k.box.width() * 1.25f, 46 * d); val h = 54 * d
        val x = k.box.centerX().coerceIn(w / 2 + 2 * d, width - w / 2 - 2 * d); val b = maxOf(k.box.top + 2 * d, h + d)
        r.set(x - w / 2, b - h, x + w / 2, b)
        lifted(c, 15 * d, ink); word(c, k.cap.text, x, r.centerY(), huge, ink.ink.toArgb(), w)
    }
    private fun lifted(c: Canvas, o: Float, ink: Ink) {
        val a = floatArrayOf(o, o, o * .45f, o * .45f, o, o, o * .45f, o * .45f)
        fill.setShadowLayer(9 * d, 0f, 3 * d, if (ink.dark) 0x99000000.toInt() else 0x402B4A2F); fill.color = ink.sheet.toArgb()
        leaf.rewind(); leaf.addRoundRect(r, a, Path.Direction.CW); c.drawPath(leaf, fill); fill.clearShadowLayer()
    }
    private fun alternatives(c: Canvas, f: Finger, ink: Ink) {
        val a = f.alts!!; r.set(f.altBox); lifted(c, 16 * d, ink)
        val w = f.altBox.width() / a.size
        a.forEachIndexed { i, s ->
            val x = f.altBox.left + w * (i + .5f)
            if (i == f.pick) { fill.color = ink.leaf.toArgb(); r.set(x - w / 2 + 4 * d, f.altBox.top + 4 * d, x + w / 2 - 4 * d, f.altBox.bottom - 4 * d); c.drawRoundRect(r, 11 * d, 11 * d, fill) }
            word(c, s, x, f.altBox.centerY(), big, if (i == f.pick) ON_LEAF else ink.ink.toArgb(), w)
        }
    }
    private fun trail(c: Canvas, ink: Ink) {
        val f = fingers.firstOrNull { it.path != null }
        val age = SystemClock.uptimeMillis() - ghostAt
        val p = f?.trail ?: ghost?.takeIf { age < 180 } ?: return
        val fade = if (f != null) 1f else 1 - age / 180f
        val n = p.size / 2; val from = maxOf(1, n - 26)
        line.color = ink.accent.toArgb()
        for (i in from until n) {
            val t = (i - from + 1f) / (n - from)
            line.alpha = (215 * t * fade).toInt(); line.strokeWidth = (2 + 7 * t) * d
            c.drawLine(p[2 * i - 2], p[2 * i - 1], p[2 * i], p[2 * i + 1], line)
        }
        line.alpha = 255
        if (f == null) postInvalidateOnAnimation()
    }

    // ---- fingers

    private fun at(x: Float, y: Float): Key? {
        val row = keys.filter { y >= it.box.top && y < it.box.bottom }.ifEmpty { keys.lastOrNull()?.let { l -> keys.filter { it.row == l.row } }.orEmpty() }
        // beside the outer letters there is no key: the nearest one is meant
        return row.minByOrNull { if (x < it.box.left) it.box.left - x else if (x > it.box.right) x - it.box.right else 0f }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val l = look ?: return false
        val i = e.actionIndex
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                if (e.getY(i) < l.top && e.actionMasked == MotionEvent.ACTION_DOWN) return false
                // the next thumb is down before the last one is up: that letter counts first
                for (f in fingers) if (f.key?.cap?.kind == Kind.Char && f.alts == null && f.path == null) finish(f)
                val k = at(e.getX(i), e.getY(i)) ?: return true
                val f = Finger(e.getPointerId(i), k, e.getX(i), e.getY(i), SystemClock.uptimeMillis())
                fingers.add(f)
                hands.feel(Feel.Key)
                when (k.cap.kind) {
                    Kind.Erase -> { hands.erase(false); repeat(f, 0) }
                    Kind.Shift -> { f.used = true; hands.press(Kind.Shift, false) }
                    else -> postDelayed({ hold(f) }, if (k.cap.kind == Kind.Char) 280L else 420L)
                }
            }
            MotionEvent.ACTION_MOVE -> for (f in fingers) {
                val p = e.findPointerIndex(f.id); if (p < 0) continue
                for (h in 0 until e.historySize) move(f, e.getHistoricalX(p, h), e.getHistoricalY(p, h), l)
                move(f, e.getX(p), e.getY(p), l)
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> fingers.find { it.id == e.getPointerId(i) }?.let { f -> move(f, e.getX(i), e.getY(i), l); finish(f); fingers.remove(f) }
            MotionEvent.ACTION_CANCEL -> fingers.clear()
        }
        invalidate()
        return true
    }

    private fun move(f: Finger, x: Float, y: Float, l: Look) {
        val k = f.key ?: return
        val step = f.path
        if (step != null) {
            if (hypot(x - f.lastX, y - f.lastY) < 3 * d) return
            f.lastX = x; f.lastY = y; step.add(x); step.add(y); f.trail.add(x); f.trail.add(y); return
        }
        val a = f.alts
        if (a != null) {
            val p = ((x - f.altBox.left) / (f.altBox.width() / a.size)).toInt().coerceIn(0, a.size - 1)
            if (p != f.pick && abs(x - f.x) > 6 * d) { f.pick = p; hands.feel(Feel.Step) }
            return
        }
        if (f.used) return
        when (k.cap.kind) {
            Kind.Space -> {
                val letter = 10 * d
                f.dx += x - f.lastX; f.lastX = x
                while (abs(f.dx) >= if (f.slid) letter else letter * 1.8f) {
                    val right = f.dx > 0
                    f.dx = if (f.slid) f.dx + (if (right) -letter else letter) else 0f
                    f.slid = true
                    if (hands.step(right)) hands.feel(Feel.Step)
                }
            }
            Kind.Char -> {
                f.trail.add(x); f.trail.add(y)
                val out = x < k.box.left - 4 * d || x > k.box.right + 4 * d || y < k.box.top - 8 * d || y > k.box.bottom + 8 * d
                if (!out) return
                val letter = k.cap.text.length == 1 && k.cap.text[0].lowercaseChar() in 'a'..'z'
                if (l.glide && letter && fingers.size == 1 && hypot(x - f.x, y - f.y) > k.box.width() * .95f) {
                    f.path = ArrayList(f.trail); f.path!!.addAll(0, listOf(f.x, f.y)); f.lastX = x; f.lastY = y
                } else if (!l.glide || !letter) f.key = at(x, y)?.takeIf { it.cap.kind == Kind.Char && y > l.top - 20 * d } ?: k
            }
            else -> {}
        }
    }

    private fun finish(f: Finger) {
        val k = f.key ?: return
        f.key = null
        if (f.used) return
        val p = f.path
        val a = f.alts
        when {
            p != null -> {
                ghost = f.trail.toList(); ghostAt = SystemClock.uptimeMillis()
                val q = keys.first { it.cap.text.equals("q", true) }.box
                val a0 = keys.first { it.cap.text.equals("a", true) }.box
                val w = q.width(); val h = a0.centerY() - q.centerY()
                hands.glide(FloatArray(p.size) { if (it % 2 == 0) (p[it] - q.left) / w else (p[it] - q.centerY()) / h * 1.35f })
            }
            a != null -> hands.char(a[f.pick])
            k.cap.kind == Kind.Char -> hands.char(k.cap.text)
            k.cap.kind == Kind.Erase -> {}
            k.cap.kind == Kind.Space -> if (!f.slid) hands.press(Kind.Space, false)
            else -> hands.press(k.cap.kind, false)
        }
    }

    private fun hold(f: Finger) {
        val k = f.key ?: return
        if (f !in fingers || f.used || f.slid || f.path != null || f.alts != null) return
        if (k.cap.kind != Kind.Char) {
            if (k.cap.kind == Kind.Globe || k.cap.kind == Kind.Lang) { f.used = true; hands.feel(Feel.Lock); hands.press(k.cap.kind, true); invalidate() }
            return
        }
        if (k.cap.more.isEmpty() || hypot(f.lastX - f.x, f.lastY - f.y) > k.box.width()) return
        val a = k.cap.more.take(7)
        val w = 44 * d; val all = w * a.size + 8 * d; val h = 54 * d
        // the first one is right above the finger; the row grows to the side with room
        val right = k.box.centerX() < width * .6f
        val list = if (right) a else a.reversed()
        val left = (if (right) k.box.centerX() - w / 2 - 4 * d else k.box.centerX() + w / 2 + 4 * d - all).coerceIn(3 * d, maxOf(3 * d, width - all - 3 * d))
        val b = maxOf(k.box.top + 2 * d, h + d)
        f.altBox = RectF(left, b - h, left + all, b); f.alts = list; f.pick = if (right) 0 else list.size - 1
        hands.feel(Feel.Edge); invalidate()
    }
    private fun repeat(f: Finger, n: Int) {
        postDelayed({
            if (f in fingers && f.key != null) {
                hands.feel(Feel.Step); hands.erase(n >= 16); repeat(f, n + 1)
            }
        }, if (n == 0) 380L else if (n < 16) maxOf(38L, 80L - n * 4) else 170L)
    }

    // ---- for people who listen to the screen

    private val touch = object : ExploreByTouchHelper(this) {
        override fun getVirtualViewAt(x: Float, y: Float) = if (y < (look?.top ?: 0f)) INVALID_ID else at(x, y)?.let(keys::indexOf) ?: INVALID_ID
        override fun getVisibleVirtualViews(ids: MutableList<Int>) { ids.addAll(keys.indices) }
        override fun onPopulateNodeForVirtualView(id: Int, node: AccessibilityNodeInfoCompat) {
            val k = keys.getOrNull(id)
            node.contentDescription = k?.cap?.say?.ifEmpty { " " } ?: " "
            val b = android.graphics.Rect(); k?.box?.round(b)
            @Suppress("DEPRECATION") node.setBoundsInParent(if (b.isEmpty) android.graphics.Rect(0, 0, 1, 1) else b)
            node.className = "android.widget.Button"
            node.addAction(AccessibilityNodeInfoCompat.ACTION_CLICK)
        }
        override fun onPerformActionForVirtualView(id: Int, action: Int, args: Bundle?): Boolean {
            val k = keys.getOrNull(id) ?: return false
            if (action != AccessibilityNodeInfoCompat.ACTION_CLICK) return false
            when (k.cap.kind) { Kind.Char -> hands.char(k.cap.text); Kind.Erase -> hands.erase(false); else -> hands.press(k.cap.kind, false) }
            sendEventForVirtualView(id, AccessibilityEvent.TYPE_VIEW_CLICKED)
            return true
        }
    }
    init { ViewCompat.setAccessibilityDelegate(this, touch) }
    override fun dispatchHoverEvent(e: MotionEvent) = touch.dispatchHoverEvent(e) || super.dispatchHoverEvent(e)

    private companion object {
        val DEEP = Color.parseColor("#8DB56A"); val DEEP_DARK = Color.parseColor("#5E8A45"); val ON_LEAF = OnLeaf.toArgb()
        /** Signs that can't stand alone are shown on a dotted circle. */
        val DOTTED = "ा ि ी ु ू े ै ो ौ ृ ् ं ँ ः ़ ॉ ॅ".split(' ').associateWith { "\u25cc$it" }
        fun mix(a: Int, b: Int, t: Float) = Color.rgb((Color.red(a) + (Color.red(b) - Color.red(a)) * t).toInt(), (Color.green(a) + (Color.green(b) - Color.green(a)) * t).toInt(), (Color.blue(a) + (Color.blue(b) - Color.blue(a)) * t).toInt())
    }
}
