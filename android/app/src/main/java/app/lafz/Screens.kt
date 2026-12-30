package app.lafz

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.text.format.DateFormat
import android.text.format.DateUtils
import androidx.activity.compose.BackHandler
import androidx.compose.animation.*
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import java.util.Date

private val TABS = listOf(Mark.Home to "Home", Mark.Book to "Words", Mark.Tone to "Tone", Mark.Gear to "Settings")

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Lafz(a: MainActivity) {
    val c = LocalInk.current
    val s by a.lafz.store.settings.collectAsState()
    var setup by rememberSaveable { mutableStateOf(!s.setupDone) }
    AnimatedContent(setup, transitionSpec = { fadeIn(tween(260)) togetherWith fadeOut(tween(160)) }, label = "setup") { first ->
        if (first) Setup(a, !s.setupDone) { a.lafz.store.change { it.copy(setupDone = true) }; setup = false } else {
            var tab by rememberSaveable { mutableIntStateOf(0) }
            BackHandler(tab != 0) { tab = 0 }
            Column(Modifier.fillMaxSize().background(c.paper)) {
                AnimatedContent(tab, Modifier.weight(1f), { fadeIn(tween(170)) togetherWith fadeOut(tween(90)) }, label = "tab") { t ->
                    when (t) {
                        0 -> Home(a) { tab = 3 }
                        1 -> Words(a)
                        2 -> Tone(a)
                        else -> SettingsScreen(a) { setup = true }
                    }
                }
                if (!WindowInsets.isImeVisible) Tabs(tab) { tab = it }
            }
        }
    }
}

@Composable
private fun Tabs(tab: Int, onPick: (Int) -> Unit) {
    val c = LocalInk.current
    val at by animateFloatAsState(tab.toFloat(), spring(.7f, 420f), label = "tab")
    Column(Modifier.fillMaxWidth().background(c.wash).windowInsetsPadding(WindowInsets.navigationBars)) {
        BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 12.dp).height(68.dp)) {
            val w = maxWidth / TABS.size
            // the leaf slides under the page that is open
            Box(Modifier.graphicsLayer { translationX = (w * at + (w - 60.dp) / 2).toPx() }.padding(top = 9.dp).size(60.dp, 31.dp).clip(leafy(15.dp)).background(c.leaf))
            Row {
                TABS.forEachIndexed { i, (m, name) ->
                    Column(Modifier.width(w).fillMaxHeight().press(role = Role.Tab) { onPick(i) }.padding(top = 13.dp), Arrangement.spacedBy(6.dp), Alignment.CenterHorizontally) {
                        Icon(m, if (i == tab) OnLeaf else c.soft, 23.dp); T(name, Type.Tiny, if (i == tab) c.ink else c.soft, lines = 1)
                    }
                }
            }
        }
    }
}

// ---- Home

@Composable
private fun Home(a: MainActivity, onFix: () -> Unit) {
    val c = LocalInk.current
    val hand = LocalFeel.current
    val app = a.lafz
    val s by app.store.settings.collectAsState()
    val h by app.store.history.collectAsState()
    val phase by app.speech.phase.collectAsPhase()
    val live by app.speech.live.collectAsState()
    var note by remember { mutableStateOf<String?>(null) }
    var leaving by remember { mutableStateOf(false) }
    var gone by remember { mutableStateOf<Said?>(null) }
    LaunchedEffect(gone) { if (gone != null) { delay(5000); gone = null } }
    fun begin(): Boolean {
        note = null
        if (!app.speech.allowed) { hand(Feel.Problem); a.allowMic(); return false }
        return app.speech.start(a, Place.Other) { r ->
            if (r.problem != null || r.text.isEmpty()) { hand(Feel.Problem); note = r.problem ?: "I didn't hear any words. Try again, a little closer." }
            else { app.store.add(r.text, r.seconds, true); hand(Feel.Done); if (!s.history) note = r.text }
        }.also { if (it) hand(Feel.Open) }
    }
    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 24.dp)) {
            item("top") {
                Column(Modifier.windowInsetsPadding(WindowInsets.statusBars).padding(horizontal = 16.dp)) {
                    Row(Modifier.padding(8.dp, 14.dp, 8.dp, 14.dp), Arrangement.spacedBy(9.dp), Alignment.CenterVertically) { Logo(30.dp); T("Lafz", Type.Brand, c.ink) }
                    Column(Modifier.fillMaxWidth().clip(leafy(56.dp, 16.dp)).background(c.tint).padding(horizontal = 16.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        Box(Modifier.fillMaxWidth().padding(12.dp, 28.dp, 12.dp, 0.dp).heightIn(min = 92.dp).semantics { liveRegion = LiveRegionMode.Polite }, Alignment.CenterStart) {
                            when (val p = phase) {
                                is Phase.Listening -> Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp)) {
                                    Row(verticalAlignment = Alignment.CenterVertically) { Clock(p.since, c.ink); Spacer(Modifier.width(18.dp)); Waves(p, app.speech.levels, Modifier.weight(1f).height(if (live.isEmpty()) 56.dp else 40.dp)) }
                                    if (live.isNotEmpty()) Live(live, Type.Lead, Modifier.fillMaxWidth().heightIn(max = 130.dp))
                                }
                                Phase.Writing -> if (live.isEmpty()) T("Writing", Type.Display, c.ink) else Live(live, Type.Lead, Modifier.fillMaxWidth().heightIn(max = 180.dp))
                                Phase.Idle -> if (note != null) T(note!!, Type.Lead, c.ink) else T("Say it.\nLafz writes it.", Type.Display, c.ink)
                            }
                        }
                        Talk(app.speech, ::begin, { leaving = it }, Modifier.padding(top = 6.dp), leaf = 122.dp, room = 176.dp)
                        T(when {
                            leaving -> "Let go to throw it away"
                            (phase as? Phase.Listening)?.byItself == true -> "Tap the leaf to finish"
                            phase is Phase.Listening -> "Let go to finish, slide left to cancel"
                            phase == Phase.Writing -> ""
                            else -> "Hold the leaf to talk, or tap it for hands-free"
                        }, Type.Small, if (leaving) c.clay else c.soft, Modifier.padding(bottom = 18.dp))
                    }
                    Scripts(s.script, { v -> app.store.change { it.copy(script = v) } }, Modifier.fillMaxWidth().padding(top = 14.dp))
                    T(when (s.script) { "english" -> "Whatever you speak, you get English."; "hindi" -> "Whatever you speak, you get हिन्दी."; "hinglish" -> "Hindi comes out in English letters."; else -> "You get the language you speak." }, Type.Small, c.soft, Modifier.fillMaxWidth().padding(top = 8.dp), androidx.compose.ui.text.style.TextAlign.Center)
                }
            }
            a.ready.missing(s)?.let { m -> item("setup") {
                Row(Modifier.padding(16.dp, 20.dp, 16.dp, 0.dp).fillMaxWidth().clip(leafy(24.dp, 8.dp)).background(c.sheet).padding(18.dp, 8.dp, 6.dp, 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    T(m, Type.Body, c.text, Modifier.weight(1f))
                    Quiet("Fix it", color = c.accent, onClick = onFix)
                }
            } }
            if (h.items.isEmpty()) item("none") {
                Column(Modifier.padding(24.dp, 30.dp)) {
                    T("What you said", Type.Head, c.ink)
                    T(if (s.history) "Everything you dictate will be listed here, so no words get lost." else "History is off. Turn it on in Settings to keep what you say.", Type.Body, c.soft, Modifier.padding(top = 6.dp))
                }
            } else item("sum") {
                Column(Modifier.padding(24.dp, 28.dp, 24.dp, 6.dp)) {
                    T("What you said", Type.Head, c.ink, Modifier.semantics { heading() })
                    if (h.seconds > 5) T("${"%,d".format(h.words)} words so far, at ${(h.words / h.seconds * 60).toInt()} words a minute.", Type.Small, c.soft)
                }
            }
            items(h.items, { it.at }) { i ->
                SaidRow(i, Modifier.animateItem(placementSpec = spring(.8f, 400f))) { app.store.forget(i.at); gone = i }
            }
        }
        AnimatedVisibility(gone != null, Modifier.align(Alignment.BottomCenter), fadeIn() + slideInVertically { it }, fadeOut() + slideOutVertically { it }) {
            Row(Modifier.padding(16.dp).fillMaxWidth().clip(leafy(20.dp)).background(c.ink).padding(start = 20.dp, end = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                T("Deleted", Type.Body, c.paper, Modifier.weight(1f))
                Quiet("Undo", color = c.paper) { gone?.let { app.store.restore(it) }; gone = null }
            }
        }
    }
}

@Composable
private fun Clock(since: Long, color: Color) {
    var t by remember { mutableIntStateOf(0) }
    LaunchedEffect(since) { while (true) { t = ((android.os.SystemClock.uptimeMillis() - since) / 1000).toInt(); delay(200) } }
    T("%d:%02d".format(t / 60, t % 60), Type.Display, color)
}

@Composable
private fun SaidRow(i: Said, modifier: Modifier, onDelete: () -> Unit) {
    val c = LocalInk.current
    val ctx = LocalContext.current
    var open by remember { mutableStateOf(false) }
    var copied by remember { mutableStateOf(false) }
    LaunchedEffect(copied) { if (copied) { delay(1600); copied = false } }
    Column(modifier.fillMaxWidth().background(c.paper).press(role = Role.Button) { open = !open }.padding(horizontal = 24.dp)) {
        T(i.text, Type.Lead, c.text, Modifier.padding(top = 16.dp), lines = if (open) Int.MAX_VALUE else 4)
        T(whenSaid(ctx, i.at), Type.Small, c.soft, Modifier.padding(top = 4.dp, bottom = if (open) 0.dp else 14.dp))
        AnimatedVisibility(open) {
            Row(Modifier.offset(x = (-12).dp).padding(bottom = 6.dp)) {
                Quiet(if (copied) "Copied" else "Copy", color = c.accent) { ctx.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Lafz", i.text)); copied = true }
                Quiet("Share") { ctx.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, i.text), null)) }
                Quiet("Delete", onClick = onDelete)
            }
        }
        Rule()
    }
}
private fun whenSaid(ctx: android.content.Context, at: Long): String {
    val time = DateFormat.getTimeFormat(ctx).format(Date(at))
    return when {
        DateUtils.isToday(at) -> time
        DateUtils.isToday(at + DateUtils.DAY_IN_MILLIS) -> "Yesterday, $time"
        else -> DateUtils.formatDateTime(ctx, at, DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_ABBREV_MONTH) + ", $time"
    }
}

// ---- The other pages

@Composable
private fun Page(title: String, lead: String, content: @Composable ColumnScope.() -> Unit) {
    val c = LocalInk.current
    Column(Modifier.fillMaxSize().background(c.paper)) {
        Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars).imePadding().verticalScroll(rememberScrollState()).padding(24.dp, 28.dp)) {
            T(title, Type.Title, c.ink, Modifier.semantics { heading() })
            T(lead, Type.Body, c.soft, Modifier.padding(top = 8.dp, bottom = 22.dp))
            content()
        }
    }
}

@Composable
private fun Words(a: MainActivity) {
    val c = LocalInk.current
    val hand = LocalFeel.current
    val focus = LocalFocusManager.current
    val store = a.lafz.store
    val s by store.settings.collectAsState()
    var long by rememberSaveable { mutableStateOf(false) }
    var from by rememberSaveable(long) { mutableStateOf("") }
    var to by rememberSaveable(long) { mutableStateOf("") }
    Page("Your words", if (long) "Say a short phrase, and Lafz writes the full text." else "Names and brands that Lafz gets wrong. It listens for them and spells them your way.") {
        Choose(listOf(false to "Names", true to "Snippets"), long) { long = it }
        Spacer(Modifier.height(22.dp))
        if (long) {
            Field(from, { from = it }, "When I say", "my address")
            Spacer(Modifier.height(16.dp))
            Field(to, { to = it }, "Write", "12 MG Road, Pune 411001", min = 2, caps = KeyboardCapitalization.Sentences)
        } else {
            Field(to, { to = it }, "Write it as", "PayKaro", caps = KeyboardCapitalization.Words)
            Spacer(Modifier.height(16.dp))
            Field(from, { from = it }, "Sounds like (optional)", "pay karo")
        }
        Spacer(Modifier.height(18.dp))
        Go(if (long) "Add snippet" else "Add name", enabled = to.isNotBlank() && (!long || from.isNotBlank())) {
            val e = Entry(from.trim(), to.trim())
            store.change { x -> if (long) x.copy(snippets = listOf(e) + x.snippets.filter { !it.from.equals(e.from, true) }) else x.copy(words = listOf(e) + x.words.filter { !it.to.equals(e.to, true) }) }
            hand(Feel.Done); from = ""; to = ""; focus.clearFocus()
        }
        Spacer(Modifier.height(26.dp))
        val list = if (long) s.snippets else s.words
        if (list.isEmpty()) T(if (long) "No snippets yet. An address, a UPI ID or a signature is a good first one." else "No names yet. Start with your own.", Type.Body, c.soft)
        for (e in list) {
            Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    T(if (long) e.from else e.to, Type.Strong, c.ink)
                    val more = if (long) e.to else if (e.from.isEmpty()) "" else "Sounds like ${e.from}"
                    if (more.isNotEmpty()) T(more, Type.Small, c.soft, lines = 3)
                }
                Quiet("Delete", color = c.soft) { store.change { x -> if (long) x.copy(snippets = x.snippets - e) else x.copy(words = x.words - e) } }
            }
            Rule()
        }
    }
}

@Composable
private fun Tone(a: MainActivity) {
    val c = LocalInk.current
    val store = a.lafz.store
    val s by store.settings.collectAsState()
    Page("A tone for each place", "Lafz sees which app you are writing in and suits the text to it.") {
        for (p in Place.entries) {
            val tone = s.tones[p] ?: "natural"
            // written by the engine itself, so this is what you will get
            val sample = remember(tone) { runCatching { Native.write("Hey Priya, I'm running late, I'll join at five thirty pm.", Settings(script = "english", tones = mapOf(p to tone)).want(p)) }.getOrDefault("") }
            T(p.title, Type.Head, c.ink, Modifier.semantics { heading() })
            T(p.apps, Type.Small, c.soft)
            Spacer(Modifier.height(12.dp))
            Choose(listOf("formal" to "Formal", "natural" to "Natural", "casual" to "Casual", "excited" to "Excited"), tone) { v -> store.change { it.copy(tones = it.tones + (p to v)) } }
            AnimatedContent(sample, Modifier.padding(top = 12.dp, bottom = 30.dp), { fadeIn(tween(180)) togetherWith fadeOut(tween(90)) }, label = "sample") { T(it, Type.Lead, c.text) }
        }
    }
}

@Composable
private fun Part(title: String, content: @Composable ColumnScope.() -> Unit) {
    val c = LocalInk.current
    T(title, Type.Head, c.ink, Modifier.padding(start = 4.dp, bottom = 10.dp).semantics { heading() })
    Column(Modifier.fillMaxWidth().clip(leafy(28.dp, 9.dp)).background(c.sheet).padding(horizontal = 18.dp, vertical = 6.dp), content = content)
    Spacer(Modifier.height(28.dp))
}
@Composable
private fun Turn(title: String, text: String, on: Boolean, onFlip: () -> Unit) {
    val c = LocalInk.current
    Row(Modifier.fillMaxWidth().press(role = Role.Switch, onClick = onFlip).semantics { stateDescription = if (on) "On" else "Off" }.padding(vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f).padding(end = 18.dp)) { T(title, Type.Strong, c.ink); if (text.isNotEmpty()) T(text, Type.Small, c.soft) }
        Flip(on)
    }
}
@Composable
private fun <V> Pick(title: String, text: String, options: List<Pair<V, String>>, chosen: V, feel: Feel? = Feel.Key, onPick: (V) -> Unit) {
    val c = LocalInk.current
    Column(Modifier.padding(vertical = 12.dp)) {
        T(title, Type.Strong, c.ink)
        if (text.isNotEmpty()) T(text, Type.Small, c.soft)
        Choose(options, chosen, Modifier.padding(top = 10.dp), feel, onPick)
    }
}

/** One thing the phone must allow: done, or a button that leads there. */
@Composable
private fun Need(title: String, text: String, ok: Boolean, button: String, onClick: () -> Unit) {
    val c = LocalInk.current
    Row(Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(vertical = 10.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        Box(Modifier.size(28.dp).clip(androidx.compose.foundation.shape.CircleShape).background(if (ok) c.leaf else c.wash), Alignment.Center) { if (ok) Icon(Mark.Check, OnLeaf, 18.dp, 2.6f) else T("!", Type.Strong, c.clay) }
        Column(Modifier.weight(1f)) { T(title, Type.Strong, c.ink); T(text, Type.Small, c.soft) }
        if (!ok) Box(Modifier.press("$button: $title", onClick = onClick).clip(leafy(16.dp)).background(c.leaf).heightIn(min = 44.dp).padding(horizontal = 16.dp), Alignment.Center) { T(button, Type.Strong, OnLeaf, lines = 1) }
    }
}

/** Keyboard, bubble or both, and everything the phone must allow for it. */
@Composable
private fun Ways(a: MainActivity, s: Settings, onSetup: () -> Unit) {
    val c = LocalInk.current
    val r = a.ready
    val keys = s.keys != false
    var asked by remember { mutableStateOf(false) }
    LaunchedEffect(r.bubble, s.bubble) { asked = false }
    val agree = remember { BringIntoViewRequester() }
    LaunchedEffect(asked) { if (asked) { delay(320); agree.bringIntoView() } }
    Part("Use Lafz as") {
        Choose(listOf(1 to "Keyboard", 2 to "Bubble", 3 to "Both"), (if (keys) 1 else 0) + if (s.bubble) 2 else 0, Modifier.padding(top = 12.dp, bottom = 8.dp)) { v -> a.lafz.store.change { it.copy(keys = v != 2, bubble = v != 1) } }
        T(if (keys && s.bubble) "Type and talk on the Lafz keyboard. The bubble floats above every keyboard." else if (keys) "Type and talk on the Lafz keyboard." else "Keep your own keyboard. A leaf floats beside it to talk to.", Type.Small, c.soft, Modifier.padding(bottom = 8.dp))
        Rule()
        Need("Microphone", if (r.mic) "Allowed. It is on only while you talk." else "To hear what you say.", r.mic, "Allow") { a.allowMic() }
        if (keys) {
            Rule()
            Need("Lafz keyboard", if (r.on) "Turned on." else "Turn on Lafz in the list of keyboards.", r.on, "Turn on") { a.turnOn() }
            if (r.on) { Rule(); Need("Keyboard in use", if (r.chosen) "Lafz." else "Another keyboard. Choose Lafz in the list.", r.chosen, "Switch") { a.choose() } }
        } else if (r.chosen) { Rule(); Need("Keyboard in use", "Still Lafz. Choose the one you want to type with.", false, "Switch") { a.choose() } }
        if (s.bubble) {
            Rule()
            Need("Floating bubble", if (r.bubble) "Turned on." else if (r.stuck) STOPPED else "Turn on Lafz bubble in the accessibility list.", r.bubble, if (r.stuck) "Open" else "Turn on") { if (r.stuck) a.turnOnBubble() else asked = true }
            AnimatedVisibility(asked && !r.bubble && !r.stuck) {
                Column(Modifier.padding(bottom = 12.dp)) {
                    T(WHY_BUBBLE, Type.Small, c.text)
                    Go("Agree and open settings", Modifier.fillMaxWidth().padding(top = 12.dp)) { a.turnOnBubble() }
                    T(RESTRICTED, Type.Small, c.soft, Modifier.padding(top = 12.dp).bringIntoViewRequester(agree))
                }
            }
            if (!r.bubble && (asked || r.stuck)) Quiet("Open App info", Modifier.offset(x = (-12).dp), c.accent) { a.about() }
            if (r.bubble && Bubble.snoozed > System.currentTimeMillis()) { Rule(); Need("Put away", "Until ${DateFormat.getTimeFormat(a).format(Date(Bubble.snoozed))}.", false, "Show now") { Bubble.wake() } }
        } else if (r.bubble) { Rule(); T("The bubble is hidden. Its service is still on in the phone, and does nothing.", Type.Small, c.soft, Modifier.padding(top = 12.dp)); Quiet("Turn the service off", Modifier.offset(x = (-12).dp), c.accent) { a.turnOnBubble() } }
        Rule()
        Row(Modifier.offset(x = (-12).dp)) { Quiet("Set up step by step", color = c.accent, onClick = onSetup) }
    }
}

@Composable
private fun SettingsScreen(a: MainActivity, onSetup: () -> Unit) {
    val c = LocalInk.current
    val app = a.lafz
    val s by app.store.settings.collectAsState()
    var sure by remember { mutableStateOf(0) }
    LaunchedEffect(sure) { if (sure != 0) { delay(4000); sure = 0 } }
    fun set(f: (Settings) -> Settings) = app.store.change(f)
    Page("Settings", a.ready.missing(s) ?: if (s.keys != false && s.bubble) "The keyboard and the bubble are both ready." else if (s.bubble) "The bubble is ready, beside your own keyboard." else "Lafz is your keyboard.") {
        Ways(a, s, onSetup)
        Part("Look") { Pick("Colours", "", Theme.entries.map { it to it.label }, s.theme) { v -> set { it.copy(theme = v) } } }
        Part("Keyboard") {
            Pick("Height", "", Height.entries.map { it to it.label }, s.height) { v -> set { it.copy(height = v) } }
            Rule()
            Pick("Open with", "", listOf(false to "Keys", true to "The leaf"), s.voiceFirst) { v -> set { it.copy(voiceFirst = v) } }
            Rule()
            Pick("Type Hindi with", if (s.hindiByRoman) "Type namaste and get नमस्ते." else "Hindi letters on the keys.", listOf(false to "हिन्दी letters", true to "English letters"), s.hindiByRoman) { v -> set { it.copy(hindiByRoman = v) } }
            Rule()
            Turn("Correct while typing", "Slips are put right when you press space. Delete brings your word back.", s.correct) { set { it.copy(correct = !it.correct) } }
            Rule()
            Turn("Glide typing", "Slide from letter to letter to write a word.", s.glide) { set { it.copy(glide = !it.glide) } }
            Rule()
            Turn("Row of numbers", "", s.numberRow) { set { it.copy(numberRow = !it.numberRow) } }
            Rule()
            Turn("Key sounds", "", s.sound) { set { it.copy(sound = !it.sound) } }
        }
        if (s.bubble) Part("Floating bubble") {
            T("It shows when a keyboard opens, except in passwords, banking and payment apps. Drag it anywhere, or drop it at the bottom to put it away for 10 minutes.", Type.Small, c.soft, Modifier.padding(vertical = 12.dp))
            Rule()
            Column(Modifier.padding(vertical = 12.dp)) {
                Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                    T("Size", Type.Strong, c.ink)
                    Box(Modifier.size(64.dp), Alignment.Center) { Box(Modifier.graphicsLayer { alpha = .45f + .55f * s.bubbleSolid }.size((42 + 22 * s.bubbleSize).dp).clip(androidx.compose.foundation.shape.CircleShape).background(c.wash), Alignment.Center) { Logo(((42 + 22 * s.bubbleSize) * .72f).dp) } }
                }
                Slide(s.bubbleSize, "Size of the bubble") { v -> set { it.copy(bubbleSize = v) } }
                T("How solid it looks", Type.Strong, c.ink, Modifier.padding(top = 10.dp))
                Slide(s.bubbleSolid, "How solid the bubble looks") { v -> set { it.copy(bubbleSolid = v) } }
            }
        }
        Part("Touch") {
            Pick("Vibration", "Each moment feels different: listening, finished, thrown away. Your phone's own vibration setting comes first.", Touch.entries.map { it to it.label }, s.touch, null) { v -> set { it.copy(touch = v) }; app.haptics.play(Feel.Open, v) }
        }
        Part("Private to this phone") {
            Turn("Keep what I say", "The last 500 dictations. Sound is never saved, and nothing from passwords or private browsing.", s.history) { set { it.copy(history = !it.history) } }
            Rule()
            Row(Modifier.offset(x = (-12).dp)) { Quiet(if (sure == 1) "Tap again to delete everything" else "Delete history", color = c.clay) { if (sure == 1) { app.store.forgetAll(); sure = 0 } else sure = 1 } }
            Rule()
            Row(Modifier.offset(x = (-12).dp)) { Quiet(if (sure == 2) "Tap again to forget them" else "Forget words learned while typing", color = c.clay) { if (sure == 2) { app.store.unlearn(); sure = 0 } else sure = 2 } }
        }
        T("Lafz ${a.packageManager.getPackageInfo(a.packageName, 0).versionName}. Speech recognition by tinyasr, silence detection by Silero, translation models by Mozilla, letters by Ek Type and Rosetta, word lists from Dakshina, Aksharantar, AOSP, OpenSubtitles and Tatoeba. Free software under the GNU GPL, version 3.", Type.Small, c.soft)
        Row(Modifier.offset(x = (-12).dp)) {
            fun open(link: String) { runCatching { a.startActivity(Intent(Intent.ACTION_VIEW, android.net.Uri.parse(link))) } }
            Quiet("Privacy policy") { open("https://lafz.arivna.com/privacy") }
            Quiet("Source code") { open("https://github.com/viroaryan/lafz-sourcecode") }
        }
    }
}
