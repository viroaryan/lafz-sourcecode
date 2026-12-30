package app.lafz

import android.annotation.SuppressLint
import android.content.Intent
import android.inputmethodservice.InputMethodService
import android.media.AudioManager
import android.os.Build
import android.text.InputType
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.FrameLayout
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.ComposeView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner

enum class Mode { Keys, Voice, Emoji }
/** What the strip above the keys shows when it is not showing words. */
enum class Tray { None, Tools, Translate }
class Note(val text: String, val button: String? = null, val act: () -> Unit = {})

/** The keyboard: to type, to talk, and to turn one language into another. */
class Keyboard : InputMethodService(), LifecycleOwner, SavedStateRegistryOwner, Hands {
    private val life = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this)
    override val lifecycle: Lifecycle get() = life
    override val savedStateRegistry get() = saved.savedStateRegistry

    lateinit var typist: Typist; private set
    var keys: KeysView? = null; private set
    var mode by mutableStateOf(Mode.Keys)
    var tray by mutableStateOf(Tray.None)
    /** Letters, symbols or numbers; the language is in the settings. */
    var page by mutableStateOf(Board.Latin)
    var secret by mutableStateOf(false); private set
    var action by mutableStateOf<Mark?>(null); private set
    var actionName by mutableStateOf("New line"); private set
    var note by mutableStateOf<Note?>(null)
    /** A text is being translated or put right. */
    var working by mutableStateOf<String?>(null); private set

    private var place = Place.Other
    private var told = 0
    /** The words said to this keyboard, not to the bubble over it. */
    val mine get() = lafz.speech.owner === this
    private var field = 0 // changes with every text field
    private var unlogged = false
    /** Talking was started from the keys, so the keys come back after it. */
    private var visit = false

    override fun onCreate() {
        super.onCreate()
        saved.performRestore(null)
        life.currentState = Lifecycle.State.CREATED
        typist = Typist(lafz) { currentInputConnection }
        lafz.speech.warm()
    }
    @SuppressLint("ClickableViewAccessibility")
    override fun onCreateInputView(): View {
        window.window!!.decorView.let { it.setViewTreeLifecycleOwner(this); it.setViewTreeSavedStateRegistryOwner(this) }
        val k = KeysView(this, this).also { keys = it }
        // the panels say how high the keyboard is; the keys fill that
        return object : FrameLayout(this) {
            override fun onMeasure(w: Int, h: Int) {
                measureChild(getChildAt(0), w, h)
                setMeasuredDimension(MeasureSpec.getSize(w), getChildAt(0).measuredHeight)
                k.measure(MeasureSpec.makeMeasureSpec(measuredWidth, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(measuredHeight, MeasureSpec.EXACTLY))
            }
        }.apply {
            isMotionEventSplittingEnabled = false
            addView(ComposeView(context).apply { setContent { Look(lafz) { Panel(this@Keyboard) } } }, MATCH_PARENT, WRAP_CONTENT)
            addView(k, MATCH_PARENT, MATCH_PARENT)
        }
    }
    override fun onEvaluateFullscreenMode() = false
    override fun onWindowShown() { super.onWindowShown(); life.currentState = Lifecycle.State.RESUMED }
    override fun onWindowHidden() {
        super.onWindowHidden()
        life.currentState = Lifecycle.State.CREATED
        lafz.store.keepLearned()
        // what was said is kept in the history, not lost with the keyboard
        if (mine && lafz.speech.phase.value is Phase.Listening) lafz.speech.stop()
    }
    override fun onDestroy() { life.currentState = Lifecycle.State.DESTROYED; super.onDestroy() }

    override fun onStartInput(info: EditorInfo, restarting: Boolean) {
        super.onStartInput(info, restarting)
        place = Place.of(info.packageName)
        val variation = info.inputType and InputType.TYPE_MASK_VARIATION
        val kind = info.inputType and InputType.TYPE_MASK_CLASS
        secret = when (kind) {
            InputType.TYPE_CLASS_TEXT -> variation == InputType.TYPE_TEXT_VARIATION_PASSWORD || variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD || variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
            InputType.TYPE_CLASS_NUMBER -> variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD
            else -> false
        }
        unlogged = info.imeOptions and EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING != 0
        val todo = if (info.imeOptions and EditorInfo.IME_FLAG_NO_ENTER_ACTION != 0) null else when (info.imeOptions and EditorInfo.IME_MASK_ACTION) {
            EditorInfo.IME_ACTION_SEND -> Mark.Send to "Send"
            EditorInfo.IME_ACTION_SEARCH -> Mark.Search to "Search"
            EditorInfo.IME_ACTION_GO -> Mark.Next to "Go"
            EditorInfo.IME_ACTION_NEXT -> Mark.Next to "Next"
            EditorInfo.IME_ACTION_DONE -> Mark.Check to "Done"
            else -> null
        }
        action = todo?.first; actionName = todo?.second ?: "New line"
        if (!restarting) {
            // what was being said was meant for the box before this one: it goes to the history, never into a password
            if (mine && lafz.speech.phase.value is Phase.Listening) { if (secret) lafz.speech.cancel() else lafz.speech.stop(); visit = false; mode = Mode.Keys }
            field++; note = null; tray = Tray.None; working = null
            page = when (kind) { InputType.TYPE_CLASS_NUMBER, InputType.TYPE_CLASS_PHONE, InputType.TYPE_CLASS_DATETIME -> Board.Pad; else -> Board.Latin }
            if (!mine || lafz.speech.phase.value == Phase.Idle) { visit = false; mode = if (lafz.store.settings.value.voiceFirst && !secret && page != Board.Pad) Mode.Voice else Mode.Keys }
        }
        typist.open(info, unlogged, secret)
        arrange()
    }
    override fun onUpdateSelection(os: Int, oe: Int, s: Int, e: Int, cs: Int, ce: Int) { super.onUpdateSelection(os, oe, s, e, cs, ce); typist.moved(s, e) }

    // ---- keys

    class Frame(val ink: Ink, val top: Float, val bottom: Float, val flat: Boolean)
    private var frame: Frame? = null
    private var laid: List<Any?> = emptyList()
    private var rows: List<List<Cap>> = emptyList()
    /** Puts the right keys in place at once, not with the next frame: a quick thumb may already be on its way to them. */
    fun arrange(f: Frame? = frame) {
        frame = f ?: return
        val s = lafz.store.settings.value
        val board = if (page == Board.Latin && s.hindiKeys && !s.hindiByRoman) Board.Hindi else page
        val what = listOf(board, typist.shift, typist.own && board == Board.Hindi, s.hindiKeys, s.hindiByRoman, s.numberRow && !f.flat)
        if (what != laid) { laid = what; rows = Layouts.rows(board, typist.shift, typist.own, s.hindiKeys, s.hindiByRoman, s.numberRow && !f.flat) }
        val v = keys ?: return
        v.visibility = if (mode == Mode.Keys) View.VISIBLE else View.GONE
        v.show(KeysView.Look(rows, f.ink, typist.shift, action, f.top, f.bottom, s.glide && board == Board.Latin && !secret, !secret))
    }

    override fun feel(f: Feel) {
        lafz.haptics.play(f)
        if (f == Feel.Key && lafz.store.settings.value.sound) getSystemService(AudioManager::class.java).playSoundEffect(AudioManager.FX_KEYPRESS_STANDARD, -1f)
    }
    override fun char(s: String) {
        note = null; tray = Tray.None
        typist.char(s)
        if (s == "'" && (page == Board.Symbols || page == Board.More)) page = Board.Latin
        arrange()
    }
    override fun erase(words: Boolean) { note = null; typist.erase(words); arrange() }
    override fun glide(path: FloatArray) { note = null; tray = Tray.None; typist.glide(path) }
    override fun press(k: Kind, long: Boolean) {
        when (k) {
            Kind.Space -> { note = null; typist.space(); if (page == Board.Symbols || page == Board.More) page = Board.Latin }
            Kind.Enter -> enter()
            Kind.Shift -> when (page) { Board.Symbols -> page = Board.More; Board.More -> page = Board.Symbols; else -> typist.shift() }
            Kind.Pages -> page = if (page == Board.Latin) Board.Symbols else Board.Latin
            Kind.Globe -> if (long || page == Board.Pad) picker() else {
                lafz.store.change { it.copy(hindiKeys = !it.hindiKeys) }
                if (page != Board.Latin) page = Board.Latin
                // told a few times, then known
                if (told++ < 2) note = Note("Hold the globe for your other keyboards")
                typist.again()
            }
            Kind.Comma -> if (long) mode = Mode.Emoji else char(",")
            else -> {}
        }
        arrange()
    }
    /** Moves the cursor by a letter; at the ends of the text there is none (the key would jump to another text box). */
    override fun step(right: Boolean): Boolean {
        val ic = currentInputConnection ?: return false
        if ((if (right) ic.getTextAfterCursor(1, 0) else ic.getTextBeforeCursor(1, 0)).isNullOrEmpty()) return false
        typist.key(if (right) android.view.KeyEvent.KEYCODE_DPAD_RIGHT else android.view.KeyEvent.KEYCODE_DPAD_LEFT)
        return true
    }
    fun enter() {
        note = null
        typist.enter()
        if (action != null) currentInputConnection?.performEditorAction(currentInputEditorInfo.imeOptions and EditorInfo.IME_MASK_ACTION)
        else if (currentInputEditorInfo?.inputType == 0) typist.key(android.view.KeyEvent.KEYCODE_ENTER)
        else typist.line()
    }
    fun type(s: String) { note = null; typist.char(s) }
    fun emoji(s: String) {
        typist.emoji(s)
        lafz.store.change { it.copy(emoji = (listOf(s) + (it.emoji - s)).take(40)) }
    }
    fun menu(id: Int) { currentInputConnection?.performContextMenuAction(id) }
    fun settings() = startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    private fun picker() = getSystemService(InputMethodManager::class.java).showInputMethodPicker()
    fun otherKeyboard() { if (Build.VERSION.SDK_INT < 28 || !switchToPreviousInputMethod()) picker() }

    // ---- talking

    fun begin(): Boolean {
        if (!lafz.speech.allowed) {
            feel(Feel.Problem)
            note = Note("Lafz needs the microphone.", "Allow it") { settings() }
            return false
        }
        if (secret) { feel(Feel.Problem); note = Note("Passwords are safer typed."); return false }
        note = null; tray = Tray.None
        val at = field
        val keep = !unlogged
        typist.enter()
        return lafz.speech.start(this, place) { r ->
            when {
                r.problem != null -> { feel(Feel.Problem); note = Note(r.problem) }
                r.text.isEmpty() -> { feel(Feel.Problem); note = Note("I didn't hear any words. Try again, a little closer.") }
                else -> {
                    val w = if (at == field) typist.say(r.text) else null
                    lafz.store.add(r.text, r.seconds, keep)
                    feel(if (w != null) Feel.Done else Feel.Problem)
                    note = if (w != null) Note("Written", "Undo") { typist.unsay(w); note = null } else Note(if (keep && lafz.store.settings.value.history) "The text box closed. Your words are saved in Lafz." else "The text box closed before the text was ready.")
                }
            }
            if (visit) { visit = false; mode = Mode.Keys }
            arrange()
        }.also { if (it) feel(Feel.Open) }
    }
    /** The leaf in the strip was tapped: there is a whole panel to talk to. */
    fun visitVoice() { visit = true; mode = Mode.Voice }
    fun drop() { feel(Feel.Drop); lafz.speech.cancel(); if (visit) { visit = false; mode = Mode.Keys } }
    fun toKeys() { if (mine && lafz.speech.phase.value is Phase.Listening) lafz.speech.stop(); visit = false; mode = Mode.Keys }

    /** The whole text, or the part that is selected, in another language; "auto" puts it right in its own. */
    fun convert(to: String) {
        val w = typist.whole() ?: run { feel(Feel.Problem); note = Note("Write something first."); tray = Tray.None; return }
        val at = field
        tray = Tray.None; note = null
        working = if (to == "auto") "Checking your writing" else "Translating"
        lafz.speech.convert(w.text, to, place) { r ->
            if (at != field) return@convert
            working = null
            when {
                r == null -> { feel(Feel.Problem); note = Note("That didn't work. Try a shorter text.") }
                r == w.text -> { feel(Feel.Done); note = Note(if (to == "auto") "Nothing to fix" else "It is already in this language") }
                typist.whole()?.text != w.text -> { feel(Feel.Problem); note = Note("The text changed meanwhile. Try again.") }
                else -> {
                    typist.replace(w, r); feel(Feel.Done)
                    note = Note(if (to == "auto") "Fixed" else "Translated", "Undo") { typist.whole()?.let { now ->
                        if (w.before >= 0 && now.text == r) typist.replace(now, w.text) else { typist.unsay(r); typist.say(w.text) }
                    }; note = null }
                }
            }
        }
    }
}
