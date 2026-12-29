package app.lafz

import android.icu.text.BreakIterator
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.text.InputType
import android.text.TextUtils
import android.view.KeyEvent
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.concurrent.Executors

/** Words for what is being typed. [replace]: the first takes its place when the word ends. */
class Offer(val word: String, val list: List<String>, val replace: Boolean)

/** Between the keys and the text box: spelling, capitals, spaces, suggestions, and taking them back. Main thread only. */
class Typist(private val app: Lafz, private val link: () -> InputConnection?) {
    var shift by mutableStateOf(Shift.Off); private set
    /** Nothing before the cursor that a vowel sign could go on. */
    var own by mutableStateOf(true); private set
    var offer by mutableStateOf(NOTHING); private set
    /** The text box has nothing in front of the cursor. */
    var blank by mutableStateOf(true); private set

    private var type = 0
    private var private = false
    private var helps = false // suggestions
    private var corrects = false
    /** The end of the text in front of the cursor, kept here so that a key need not wait for the app. */
    private val near = StringBuilder()
    private var start = -1; private var end = -1
    private val due = ArrayDeque<Int>() // cursor places our own edits lead to
    private class Back(val typed: String, val now: String)
    private var back: Back? = null
    private var insist = ""
    /** A picked or drawn word: the space comes with the next one. */
    private var owed = false
    private var spaceAt = 0L; private var shiftAt = 0L
    private var gen = 0
    private val main = Handler(Looper.getMainLooper())
    private val desk = Executors.newSingleThreadExecutor { Thread(it, "lafz-words").apply { priority = Thread.MAX_PRIORITY - 1 } }
    private val set get() = app.store.settings.value
    private val hindi get() = set.hindiKeys
    private val roman get() = set.hindiKeys && set.hindiByRoman

    fun open(info: EditorInfo, private: Boolean, secret: Boolean) {
        type = info.inputType; this.private = private || secret
        val text = type and InputType.TYPE_MASK_CLASS == InputType.TYPE_CLASS_TEXT
        val v = type and InputType.TYPE_MASK_VARIATION
        helps = text && !secret && v != InputType.TYPE_TEXT_VARIATION_URI && v != InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS && v != InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS
        corrects = helps && type and InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS == 0 && v != InputType.TYPE_TEXT_VARIATION_FILTER
        start = info.initialSelStart; end = info.initialSelEnd; due.clear()
        shift = Shift.Off
        read(if (Build.VERSION.SDK_INT >= 30) info.getInitialTextBeforeCursor(KEEP, 0) else null)
    }
    private fun read(first: CharSequence? = null) {
        near.setLength(0); near.append(first ?: link()?.getTextBeforeCursor(KEEP, 0) ?: "")
        back = null; owed = false
        look()
    }
    fun moved(s: Int, e: Int) {
        val mine = if (s == e) due.indexOf(e) else -1
        if (mine >= 0) { repeat(mine + 1) { due.removeFirst() }; if (due.isEmpty()) { start = e; end = e }; return }
        if (s == e && e == end && start == end && due.isEmpty()) return
        due.clear(); start = s; end = e
        read()
    }

    // ---- edits

    private fun put(s: String) {
        val ic = link() ?: return
        ic.commitText(s, 1)
        near.append(s)
        if (near.length > KEEP * 2) near.delete(0, near.length - KEEP)
        if (start >= 0) { start = minOf(start, end) + s.length; end = start; due.add(end) }
    }
    private fun cut(n: Int) {
        val ic = link() ?: return
        ic.deleteSurroundingText(n, 0)
        near.setLength((near.length - n).coerceAtLeast(0))
        if (end >= n) { end -= n; start = end; due.add(end) }
    }
    private inline fun together(f: () -> Unit) { val ic = link(); ic?.beginBatchEdit(); f(); ic?.endBatchEdit() }
    private fun swap(old: String, new: String) = together { cut(old.length); put(new) }

    /** After every edit: capitals, vowel signs, suggestions. */
    private fun look(suggest: Boolean = true) {
        blank = near.isEmpty()
        val l = near.lastOrNull()
        own = l == null || !(l in 'क'..'ह' || l == '\u093c' || l in '\u0958'..'\u095f')
        if (shift != Shift.Lock) shift = if (!(hindi && !roman) && type and InputType.TYPE_MASK_CLASS == InputType.TYPE_CLASS_TEXT && TextUtils.getCapsMode(near, near.length, type and CAPS) != 0) Shift.Once else Shift.Off
        if (suggest) ask()
    }
    private fun before(w: String) = near.substring((near.length - w.length - 160).coerceAtLeast(0), near.length - w.length)
    private fun ask() {
        val g = ++gen
        if (!helps) { offer = NOTHING; return }
        val w = tail(); val b = before(w); val h = roman && w.isNotEmpty() && w[0] < '\u0900'
        desk.execute { if (g == gen) { val o = find(b, w, h); main.post { if (g == gen) offer = o } } }
    }
    private fun find(b: String, w: String, h: Boolean): Offer = try {
        val l = Native.suggest(b, w, h).split('\n')
        Offer(w, l.drop(1).filter { it.isNotEmpty() }, l[0] == "1")
    } catch (_: Throwable) { Offer(w, emptyList(), false) }

    /** The word the cursor stands behind; empty in the middle of an address, a tag or a number. */
    private fun tail(): String {
        var i = near.length
        while (i > 0 && (near[i - 1].isWordy() || near[i - 1] == '\'')) i--
        while (i < near.length && near[i] == '\'') i++
        if (i == near.length || near.length - i > 40) return ""
        if (i > 0 && (near[i - 1] in "@#/\\_&" || near[i - 1].isDigit() || near[i - 1] == '.' && i > 1 && !near[i - 2].isWhitespace())) return ""
        return near.substring(i)
    }

    /** The word is over: put it right, or learn it. */
    private fun close() {
        val w = tail()
        if (w.isEmpty() || !helps) return
        val h = roman && w[0] < '\u0900'
        if (w != insist && (h || corrects && set.correct)) {
            val o = if (offer.word == w && offer.list.isNotEmpty()) offer else find(before(w), w, h)
            if (o.replace && o.list.isNotEmpty() && o.list[0] != w) { swap(w, o.list[0]); back = Back(w, o.list[0]); return }
        }
        learn(w)
    }
    private fun learn(w: String, times: Int = 1) {
        if (private || w.length !in 2..24 || times == 1 && w.length < 3 || roman) return
        // a capital at the start of a sentence says nothing about the word
        val first = near.length - w.length
        val x = if (w[0].isUpperCase() && w.drop(1).none { it.isUpperCase() } && TextUtils.getCapsMode(near, first.coerceAtLeast(0), CAPS_SENTENCE) != 0) w.lowercase() else w
        if (times > 1 || !Native.known(x)) app.store.learn(x, times)
    }

    // ---- keys

    fun char(s: String) {
        val wordy = s[0].isWordy()
        if (wordy) {
            back = null
            if (owed && near.isNotEmpty() && !near.last().isWhitespace() && s[0].category != CharCategory.NON_SPACING_MARK && s[0].category != CharCategory.COMBINING_SPACING_MARK) put(" ")
            owed = false
            put(s)
        } else {
            back = null
            if (s != "'" && s != "-" && s != "_" && s != "@") close()
            owed = owed && s[0] in ".,?!;:।)"
            put(s)
            back = back?.let { Back(it.typed + s, it.now + s) }
        }
        if (shift == Shift.Once) shift = Shift.Off
        look()
    }
    fun space() {
        val now = SystemClock.uptimeMillis()
        val l = near.lastOrNull()
        val twice = l == ' ' && now - spaceAt < 700 && near.length > 1 && (near[near.length - 2].let { it.isWordy() || it.isDigit() || it in ")\"'”’" }) && type and InputType.TYPE_MASK_CLASS == InputType.TYPE_CLASS_TEXT
        spaceAt = now
        if (twice) { back = null; val dev = near[near.length - 2].let { it in '\u0900'..'\u097f' }; together { cut(1); put(if (dev) "। " else ". ") }; spaceAt = 0 }
        else { back = null; if (!owed) close(); owed = false; put(" "); back = back?.let { Back(it.typed + " ", it.now + " ") } }
        look()
    }
    /** Before the enter key does its work. */
    fun enter() { back = null; close(); back = null; owed = false }
    fun line() { put("\n"); look() }

    fun erase(words: Boolean) {
        val ic = link() ?: return
        val b = back; back = null; owed = false; spaceAt = 0
        if (start != end) { ic.commitText("", 1); end = minOf(start, end); start = end; due.add(end); near.setLength(0); near.append(ic.getTextBeforeCursor(KEEP, 0) ?: ""); return look() }
        // straight after a correction, it is the correction that goes
        if (b != null && near.endsWith(b.now)) {
            swap(b.now, b.typed)
            val w = b.typed.trimEnd { !it.isWordy() }
            if (w.isNotEmpty()) { insist = w; learn(w, 2) }
            return look()
        }
        if (type == 0 || near.isEmpty()) { key(KeyEvent.KEYCODE_DEL); return }
        if (words) { val t = near.trimEnd().dropLastWhile { !it.isWhitespace() }.length; cut((near.length - t).coerceAtLeast(1)) } else cut(last())
        look()
    }
    /** How long the last letter is: an emoji can be many. */
    private fun last(): Int {
        val c = near.last()
        if (!c.isLowSurrogate() && c != '\u200d' && c != '\ufe0f' && c != '\u20e3') return 1
        val b = BreakIterator.getCharacterInstance(); val s = near.toString(); b.setText(s)
        val e = b.last(); val p = b.previous()
        return if (p == BreakIterator.DONE) 1 else e - p
    }
    fun key(k: Int) { val ic = link() ?: return; val t = SystemClock.uptimeMillis(); for (a in intArrayOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) ic.sendKeyEvent(KeyEvent(t, t, a, k, 0, 0, -1, 0, KeyEvent.FLAG_SOFT_KEYBOARD or KeyEvent.FLAG_KEEP_TOUCH_MODE)) }

    fun shift() {
        val t = SystemClock.uptimeMillis()
        shift = when { shift == Shift.Lock -> Shift.Off; t - shiftAt < 330 -> Shift.Lock; shift == Shift.Once -> Shift.Off; else -> Shift.Once }
        shiftAt = t
    }
    /** The language of the keys has changed. */
    fun again() { if (shift == Shift.Lock) shift = Shift.Off; look() }

    fun pick(s: String) {
        val w = tail()
        back = null
        if (w.isNotEmpty()) { if (s == w) { insist = w; learn(w, 2) } else swap(w, s) }
        else together { if (near.isNotEmpty() && !near.last().isWhitespace() && near.last() !in OPEN) put(" "); put(s) }
        owed = true
        look()
    }
    fun glide(path: FloatArray) {
        val b = near.toString().takeLast(160)
        val g = ++gen
        desk.execute {
            val l = try { Native.glide(b, path).split('\n').filter { it.isNotEmpty() } } catch (_: Throwable) { emptyList() }
            main.post {
                if (l.isEmpty() || g != gen) return@post
                val up = shift
                val all = l.map { if (up == Shift.Lock) it.uppercase() else if (up == Shift.Once) it.replaceFirstChar(Char::uppercase) else it }
                together { if (near.isNotEmpty() && !near.last().isWhitespace() && near.last() !in OPEN) put(" "); put(all[0]) }
                back = Back("", all[0]); owed = true
                look(roman)
                if (!roman) offer = Offer(all[0], all, false)
            }
        }
    }
    fun emoji(s: String) { back = null; owed = false; put(s); look() }

    // ---- dictation and whole texts

    /** Puts dictated text in, with a space before it where one is needed. What went in, or null. */
    fun say(text: String): String? {
        if (link() == null) return null
        val l = near.lastOrNull()
        val out = if (l == null || l.isWhitespace() || l in OPEN) text else " $text"
        back = null; put(out); owed = false; look()
        return out
    }
    fun unsay(s: String) { val t = link()?.getTextBeforeCursor(s.length, 0)?.toString(); if (t == s) { due.clear(); link()?.deleteSurroundingText(s.length, 0); end = -1; start = -1; read() } }

    /** The selected text, or all of it (up to a long letter), to be replaced as one. */
    class Whole(val text: String, val before: Int, val after: Int)
    fun whole(): Whole? {
        val ic = link() ?: return null
        val s = ic.getSelectedText(0)?.toString()
        if (!s.isNullOrEmpty()) return Whole(s, -1, 0)
        val b = ic.getTextBeforeCursor(6000, 0)?.toString().orEmpty(); val a = ic.getTextAfterCursor(6000, 0)?.toString().orEmpty()
        return if ((b + a).isBlank()) null else Whole(b + a, b.length, a.length)
    }
    fun replace(w: Whole, new: String) {
        val ic = link() ?: return
        ic.beginBatchEdit()
        if (w.before >= 0) ic.deleteSurroundingText(w.before, w.after)
        ic.commitText(new, 1)
        ic.endBatchEdit()
        due.clear(); start = -1; end = -1; read()
    }

    companion object {
        private const val KEEP = 240
        private const val CAPS = InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS or InputType.TYPE_TEXT_FLAG_CAP_WORDS or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
        private const val CAPS_SENTENCE = InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
        private const val OPEN = "([{\"'“‘/@#-₹$"
        val NOTHING = Offer("", emptyList(), false)
        fun Char.isWordy() = isLetter() || category == CharCategory.NON_SPACING_MARK || category == CharCategory.COMBINING_SPACING_MARK
    }
}
