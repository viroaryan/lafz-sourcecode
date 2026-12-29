package app.lafz

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.InputMethod
import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.PixelFormat
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings.Secure
import android.text.InputType
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.view.WindowManager.LayoutParams
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import android.view.inputmethod.EditorInfo
import android.widget.FrameLayout
import androidx.annotation.RequiresApi
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import kotlin.math.hypot

/**
 * The leaf that floats beside any other keyboard. It is an accessibility service because only those may see that a
 * keyboard is open, and write into the text box in use. It looks at nothing but that.
 */
class Bubble : AccessibilityService(), LifecycleOwner, SavedStateRegistryOwner {
    private val life = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this)
    override val lifecycle: Lifecycle get() = life
    override val savedStateRegistry get() = saved.savedStateRegistry
    private val main = Handler(Looper.getMainLooper())
    private val wm get() = getSystemService(WindowManager::class.java)
    private val d get() = resources.displayMetrics.density

    private var view: Handle? = null
    private val spot = params(LayoutParams.WRAP_CONTENT)
    private var target: View? = null
    private var over by mutableStateOf(false) // the target
    private var held by mutableStateOf(false)
    private var note by mutableStateOf<Note?>(null)
    private var snoozed = 0L
    private var keyboardTop = 0

    override fun onCreate() { super.onCreate(); saved.performRestore(null); life.currentState = Lifecycle.State.CREATED }
    override fun onServiceConnected() { on = true; life.currentState = Lifecycle.State.RESUMED; if (view == null) make(View.GONE); soon() }
    override fun onUnbind(i: Intent?): Boolean { on = false; close(); return super.onUnbind(i) }
    override fun onDestroy() { on = false; close(); life.currentState = Lifecycle.State.DESTROYED; super.onDestroy() }
    override fun onInterrupt() {}
    override fun onAccessibilityEvent(e: AccessibilityEvent) = soon()
    override fun onConfigurationChanged(c: android.content.res.Configuration) { super.onConfigurationChanged(c); close(); soon() }
    @RequiresApi(33)
    override fun onCreateInputMethod() = object : InputMethod(this) {
        override fun onStartInput(a: EditorInfo, restarting: Boolean) { super.onStartInput(a, restarting); soon() }
        override fun onFinishInput() { super.onFinishInput(); soon() }
    }

    private var waiting = false
    private val look = Runnable { waiting = false; look() }
    /** Not put off by further events: a screen that never rests must not keep the bubble away. */
    private fun soon() { if (!waiting) { waiting = true; main.postDelayed(look, 70) } }
    private fun look() {
        val busy = lafz.speech.phase.value != Phase.Idle && view?.visibility == View.VISIBLE || held
        val top = keyboard()
        if (top != null) keyboardTop = top
        val want = busy || top != null && lafz.store.settings.value.bubble && SystemClock.uptimeMillis() > snoozed && !ours() && welcome()
        if (want) show() else hide()
    }
    /** Where the open keyboard begins, or null when none is open. */
    private fun keyboard(): Int? {
        val w = try { windows.firstOrNull { it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD } } catch (_: Exception) { null } ?: return null
        val r = Rect().also(w::getBoundsInScreen); val h = resources.displayMetrics.heightPixels
        if (r.height() < 80 * d) return null
        return if (r.top < h / 4) (h * .56f).toInt() else r.top
    }
    private fun ours() = Secure.getString(contentResolver, Secure.DEFAULT_INPUT_METHOD).orEmpty().startsWith("$packageName/")
    /** A place for text, and not for secrets. */
    private fun welcome(): Boolean {
        val i = if (Build.VERSION.SDK_INT >= 33) inputMethod?.takeIf { it.currentInputStarted }?.currentInputEditorInfo else null
        if (i != null) return text(i.inputType) && !private(i.packageName)
        val n = findFocus(AccessibilityNodeInfo.FOCUS_INPUT) ?: return false
        return n.isEditable && !n.isPassword && (n.inputType == 0 || text(n.inputType)) && !private(n.packageName?.toString())
    }
    private fun text(t: Int): Boolean {
        val v = t and InputType.TYPE_MASK_VARIATION
        return t and InputType.TYPE_MASK_CLASS == InputType.TYPE_CLASS_TEXT && v != InputType.TYPE_TEXT_VARIATION_PASSWORD && v != InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD && v != InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
    }

    // ---- the window

    private fun params(w: Int) = LayoutParams(w, LayoutParams.WRAP_CONTENT, LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
        LayoutParams.FLAG_NOT_FOCUSABLE or LayoutParams.FLAG_NOT_TOUCH_MODAL or LayoutParams.FLAG_LAYOUT_IN_SCREEN or LayoutParams.FLAG_LAYOUT_NO_LIMITS, PixelFormat.TRANSLUCENT).apply { title = "Lafz bubble" }

    private fun show() {
        val s = lafz.store.settings.value
        if (!held) {
            spot.gravity = Gravity.TOP or if (s.bubbleRight) Gravity.RIGHT else Gravity.LEFT
            spot.x = 0
            val h = resources.displayMetrics.heightPixels
            spot.y = (if (s.bubbleY < 0) keyboardTop - (side(s) + 34 * d).toInt() else (s.bubbleY * h).toInt()).coerceIn((40 * d).toInt(), h - (90 * d).toInt())
            spot.alpha = if (lafz.speech.phase.value == Phase.Idle && note == null) .35f + .65f * s.bubbleSolid else 1f
        }
        val v = view
        if (v != null) {
            if (v.visibility != View.VISIBLE) { v.visibility = View.VISIBLE; lafz.speech.warm() }
            try { wm.updateViewLayout(v, spot) } catch (_: Exception) {}
        } else make()
    }
    /** The window stays, out of sight, between keyboards: so the leaf is there the moment one opens. */
    private fun make(seen: Int = View.VISIBLE) {
        if (seen == View.VISIBLE) lafz.speech.warm()
        view = Handle(this).also { h ->
            h.visibility = seen
            h.setViewTreeLifecycleOwner(this); h.setViewTreeSavedStateRegistryOwner(this)
            h.addView(ComposeView(this).apply { setContent { Look(lafz) { Face() } } })
            try { wm.addView(h, spot) } catch (_: Exception) { view = null }
        }
    }
    private fun hide() {
        note = null; drop()
        view?.visibility = View.GONE
    }
    private fun close() {
        note = null; drop()
        view?.let { try { wm.removeViewImmediate(it) } catch (_: Exception) {} }
        view = null
    }
    private fun drop() { target?.let { try { wm.removeViewImmediate(it) } catch (_: Exception) {} }; target = null; over = false }
    private fun side(s: Settings) = (42 + 22 * s.bubbleSize) * d

    /** Tap: talk hands-free. Hold: talk until the finger lifts. Drag: put it somewhere else, or away for a while. */
    @SuppressLint("ViewConstructor")
    private inner class Handle(ctx: Context) : FrameLayout(ctx) {
        private var x0 = 0f; private var y0 = 0f; private var moving = false; private var talking = false
        private val hold = Runnable { if (begin()) talking = true }
        init { contentDescription = "Talk with Lafz"; importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES }
        override fun onInterceptTouchEvent(e: MotionEvent) = lafz.speech.phase.value == Phase.Idle && note == null
        override fun performClick(): Boolean { super.performClick(); if (begin()) lafz.speech.byItself(); return true }
        override fun onTouchEvent(e: MotionEvent): Boolean {
            val x = e.rawX; val y = e.rawY
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> { x0 = x; y0 = y; moving = false; talking = false; held = true; main.postDelayed(hold, 260) }
                MotionEvent.ACTION_MOVE -> {
                    if (!moving && !talking && hypot(x - x0, y - y0) > 12 * d) {
                        main.removeCallbacks(hold); moving = true; lafz.haptics.play(Feel.Lock); away()
                    }
                    if (moving) {
                        val h = resources.displayMetrics.heightPixels; val w = resources.displayMetrics.widthPixels
                        spot.gravity = Gravity.TOP or Gravity.LEFT; spot.x = (x - width / 2).toInt(); spot.y = (y - height / 2).toInt(); spot.alpha = 1f
                        try { wm.updateViewLayout(this, spot) } catch (_: Exception) {}
                        val o = y > h - 170 * d && x > w * .15f && x < w * .85f
                        if (o != over) { over = o; lafz.haptics.play(Feel.Edge) }
                    }
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    main.removeCallbacks(hold); held = false
                    val gone = e.actionMasked == MotionEvent.ACTION_CANCEL
                    when {
                        talking -> if (gone) { lafz.haptics.play(Feel.Drop); lafz.speech.cancel(); settle() } else { lafz.haptics.play(Feel.Close); lafz.speech.stop() }
                        moving && over && !gone -> { snoozed = SystemClock.uptimeMillis() + 10 * 60_000; lafz.haptics.play(Feel.Drop); hide() }
                        moving -> {
                            val h = resources.displayMetrics.heightPixels
                            lafz.store.change { it.copy(bubbleRight = x > resources.displayMetrics.widthPixels / 2, bubbleY = ((y - height / 2) / h).coerceIn(.03f, .9f)) }
                            lafz.haptics.play(Feel.Key); drop(); show()
                        }
                        !gone -> performClick()
                    }
                }
            }
            return true
        }
    }
    /** Where it can be dropped to be left alone for a while. */
    private fun away() {
        val p = params(LayoutParams.WRAP_CONTENT).apply { gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL; y = (70 * d).toInt(); flags = flags or LayoutParams.FLAG_NOT_TOUCHABLE }
        target = FrameLayout(this).also { f ->
            f.setViewTreeLifecycleOwner(this); f.setViewTreeSavedStateRegistryOwner(this)
            f.addView(ComposeView(this).apply { setContent { Look(lafz) {
                val c = LocalInk.current
                val big by animateFloatAsState(if (over) 1.1f else 1f, spring(.6f, 500f), label = "big")
                Row(Modifier.padding(20.dp).graphicsLayer { scaleX = big; scaleY = big }.shadow(10.dp, leafy(26.dp)).clip(leafy(26.dp)).background(if (over) c.leaf else c.sheet).padding(horizontal = 20.dp, vertical = 14.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
                    Icon(Mark.Close, if (over) OnLeaf else c.ink, 20.dp); T("Hide for 10 minutes", Type.Strong, if (over) OnLeaf else c.ink)
                }
            } } })
            try { wm.addView(f, p) } catch (_: Exception) { target = null }
        }
    }

    @Composable
    private fun Face() {
        val c = LocalInk.current
        val s by lafz.store.settings.collectAsState()
        val phase by lafz.speech.phase.collectAsPhase()
        val now = when { phase is Phase.Listening -> 1; phase == Phase.Writing -> 2; note != null -> 3; else -> 0 }
        Box(Modifier.padding(horizontal = 5.dp, vertical = 12.dp)) {
            AnimatedContent(now, transitionSpec = { ((fadeIn(tween(140)) + scaleIn(spring(.7f, 500f), .85f)) togetherWith fadeOut(tween(70))).using(SizeTransform(false) { _, _ -> tween(0) }) }, contentAlignment = if (s.bubbleRight) Alignment.CenterEnd else Alignment.CenterStart, label = "face") { w ->
                when (w) {
                    1 -> Pill {
                        Round(Mark.Close, "Throw away", false) { lafz.haptics.play(Feel.Drop); lafz.speech.cancel(); settle() }
                        Waves(phase, lafz.speech.levels, Modifier.size(112.dp, 34.dp), 7.dp)
                        Round(Mark.Check, "Finish and write", true) { lafz.haptics.play(Feel.Close); lafz.speech.stop() }
                    }
                    2 -> Pill { Waves(phase, lafz.speech.levels, Modifier.padding(horizontal = 12.dp).size(90.dp, 34.dp), 7.dp) }
                    3 -> note?.let { n -> Pill {
                        T(n.text, Type.Small, c.text, Modifier.padding(start = 14.dp, end = if (n.button == null) 14.dp else 0.dp).widthIn(max = 230.dp))
                        if (n.button != null) Quiet(n.button, color = c.accent, onClick = n.act)
                    } }
                    else -> {
                        val z = (42 + 22 * s.bubbleSize).dp
                        val big by animateFloatAsState(if (held) 1.12f else 1f, spring(.55f, 500f), label = "held")
                        Box(Modifier.graphicsLayer { scaleX = big; scaleY = big }.shadow(4.dp, CircleShape).size(z).clip(CircleShape).background(c.sheet), Alignment.Center) { Canvas(Modifier.size(z * .72f)) { leaf(center, size.width, c.leaf, OnLeaf) } }
                    }
                }
            }
        }
    }
    @Composable
    private fun Pill(content: @Composable RowScope.() -> Unit) {
        val c = LocalInk.current
        Row(Modifier.padding(horizontal = 3.dp).shadow(8.dp, CircleShape).clip(CircleShape).background(c.sheet).heightIn(min = 54.dp).padding(5.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically, content)
    }
    @Composable
    private fun Round(m: Mark, label: String, main: Boolean, onClick: () -> Unit) {
        val c = LocalInk.current
        Box(Modifier.press(label, onClick = onClick).size(44.dp).clip(CircleShape).background(if (main) c.leaf else c.wash), Alignment.Center) { Icon(m, if (main) OnLeaf else c.ink, 22.dp, 2f) }
    }

    // ---- talking

    private fun tell(n: Note, ms: Long = 4500) {
        note = n; show()
        main.postDelayed({ if (note === n) { note = null; settle() } }, ms)
    }
    private fun settle() { note = null; show(); soon() }

    private fun begin(): Boolean {
        if (!lafz.speech.allowed) {
            lafz.haptics.play(Feel.Problem)
            tell(Note("Lafz needs the microphone.", "Allow it") { startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); settle() })
            return false
        }
        note = null
        val pkg = app()
        val keep = Build.VERSION.SDK_INT < 33 || (inputMethod?.currentInputEditorInfo?.imeOptions ?: 0) and EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING == 0
        return lafz.speech.start(Place.of(pkg)) { r ->
            when {
                r.problem != null -> { lafz.haptics.play(Feel.Problem); tell(Note(r.problem)) }
                r.text.isEmpty() -> { lafz.haptics.play(Feel.Problem); tell(Note("I didn't hear any words."), 2500) }
                else -> {
                    lafz.store.add(r.text, r.seconds, keep)
                    // another app, or a password, may be in front by now
                    val undo = if (app() == pkg && welcome()) put(r.text) else null
                    if (undo != null) { lafz.haptics.play(Feel.Done); tell(Note("Written", "Undo") { undo(); settle() }) }
                    else {
                        getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Lafz", r.text))
                        lafz.haptics.play(Feel.Problem); tell(Note("Copied. Press the text box and choose Paste."), 6000)
                    }
                }
            }
        }.also { if (it) { lafz.haptics.play(Feel.Open); show() } }
    }

    private fun app() = (if (Build.VERSION.SDK_INT >= 33) inputMethod?.takeIf { it.currentInputStarted }?.currentInputEditorInfo?.packageName else null) ?: findFocus(AccessibilityNodeInfo.FOCUS_INPUT)?.packageName?.toString()

    /** Writes into the text box in use. How to take it back, or null when there was no way in. */
    private fun put(text: String): (() -> Unit)? {
        fun spaced(l: Char?) = if (l == null || l.isWhitespace() || l in "([{\"'“‘/@#-₹$") text else " $text"
        if (Build.VERSION.SDK_INT >= 33) {
            val im = inputMethod; val ic = im?.currentInputConnection
            if (im != null && ic != null && im.currentInputStarted) {
                val b = ic.getSurroundingText(1, 0, 0)
                val out = spaced(b?.let { if (it.selectionStart > 0) it.text.getOrNull(it.selectionStart - 1) else null })
                ic.commitText(out, 1, null)
                return {
                    val n = ic.getSurroundingText(out.length, 0, 0)
                    if (n != null && n.text.take(n.selectionStart).endsWith(out)) ic.deleteSurroundingText(out.length, 0)
                }
            }
        }
        val n = findFocus(AccessibilityNodeInfo.FOCUS_INPUT)?.takeIf { it.isEditable } ?: return null
        val was = if (n.isShowingHintText) "" else n.text?.toString().orEmpty()
        val a = n.textSelectionStart.let { if (it < 0 || it > was.length) was.length else it }; val b = n.textSelectionEnd.coerceIn(a, was.length)
        val out = spaced(was.getOrNull(a - 1))
        if (!write(n, was.substring(0, a) + out + was.substring(b), a + out.length)) return null
        return { write(n, was, a) }
    }
    private fun write(n: AccessibilityNodeInfo, s: String, at: Int): Boolean {
        if (!n.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, s) })) return false
        n.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, Bundle().apply { putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, at); putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, at) })
        return true
    }

    companion object {
        /** The user has turned it on in the phone's settings. */
        var on by mutableStateOf(false); private set
        private val PRIVATE = listOf("bank", "paisa", "paytm", "phonepe", "upiapp", "bhim", "mobikwik", "freecharge", "com.sbi", "yono", "icici", "hdfc", "axis", "kotak", "cred", "wallet", "paypal", "payment",
            "bitwarden", "lastpass", "onepassword", "1password", "keepass", "dashlane", "enpass", "authenticator", "zerodha", "groww", "upstox")
        private fun private(p: String?) = p != null && PRIVATE.any { it in p.lowercase() }
    }
}
