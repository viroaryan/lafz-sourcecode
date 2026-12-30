package app.lafz

import android.annotation.SuppressLint
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs

private val STRIP = 48.dp

/** Everything of the keyboard but the keys themselves; those lie over it (see [KeysView]). */
@Composable
fun Panel(k: Keyboard) {
    val c = LocalInk.current
    val s by k.lafz.store.settings.collectAsState()
    SideEffect {
        val w = k.window.window!!
        @Suppress("DEPRECATION") if (android.os.Build.VERSION.SDK_INT < 35) w.navigationBarColor = c.board.toArgb()
        if (android.os.Build.VERSION.SDK_INT >= 29) w.isNavigationBarContrastEnforced = false
        WindowCompat.getInsetsController(w, w.decorView).isAppearanceLightNavigationBars = !c.dark
    }
    // with gestures, Android puts its own two buttons for keyboards beside the bar, higher than the space it asks for
    val bar = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val foot = if (bar > 0.dp) maxOf(bar, 44.dp) else 6.dp
    val flat = LocalConfiguration.current.screenHeightDp < 480
    val high = STRIP + (if (flat) 40.dp else (s.height.row - if (s.numberRow) 6 else 0).dp) * (if (s.numberRow && !flat) 5 else 4)
    val px = LocalDensity.current
    // read here, so that a change of any of them draws the keys again
    listOf(k.page, k.typist.shift, k.typist.own, k.action, k.secret, k.mode, s)
    SideEffect { k.arrange(Keyboard.Frame(c, with(px) { STRIP.toPx() }, with(px) { foot.toPx() }, flat)) }
    Box(Modifier.fillMaxWidth().background(c.board).padding(bottom = foot).height(high)) {
        when (k.mode) {
            Mode.Keys -> Strip(k, s)
            Mode.Voice -> VoicePanel(k, s, flat)
            Mode.Emoji -> EmojiPanel(k, s)
        }
    }
}

// ---- above the keys

@Composable
private fun Strip(k: Keyboard, s: Settings) {
    val c = LocalInk.current
    val all by k.lafz.speech.phase.collectAsPhase()
    val phase = if (k.mine) all else Phase.Idle
    val live by k.lafz.speech.live.collectAsState()
    var leaving by remember { mutableStateOf(false) }
    val o = k.typist.offer
    val tools = k.tray == Tray.Tools || k.tray == Tray.None && k.typist.blank && !k.secret
    val show = when {
        phase != Phase.Idle -> 0
        k.working != null -> 1
        k.note != null -> 2
        k.tray == Tray.Translate -> 3
        k.secret -> 6
        tools -> 4
        else -> 5
    }
    Row(Modifier.fillMaxWidth().height(STRIP).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        if (show >= 3 && !k.secret) {
            val open = tools || k.tray == Tray.Translate
            Tool(if (open) Mark.Less else Mark.Grid, if (open) "Suggestions" else "Tools") { k.tray = if (open && !k.typist.blank) Tray.None else if (k.tray == Tray.Translate) Tray.Tools else Tray.Tools }
        } else Spacer(Modifier.width(8.dp))
        AnimatedContent(show, Modifier.weight(1f), { fadeIn(tween(130)) togetherWith fadeOut(tween(70)) }, contentAlignment = Alignment.CenterStart, label = "strip") { w ->
            Row(Modifier.fillMaxWidth().height(STRIP).semantics { if (w < 3) liveRegion = LiveRegionMode.Polite }, verticalAlignment = Alignment.CenterVertically) {
                when (w) {
                    0 -> if (leaving) T("Let go to throw it away", Type.Small, c.clay, Modifier.padding(start = 8.dp)) else {
                        Waves(phase, k.lafz.speech.levels, (if (live.isEmpty()) Modifier.weight(1f) else Modifier.width(54.dp)).height(32.dp).padding(horizontal = 8.dp), 7.dp)
                        if (live.isNotEmpty()) Live(live, Type.Small, Modifier.weight(1f).heightIn(max = 42.dp).padding(end = 6.dp))
                    }
                    1 -> { Busy(); T(k.working ?: "", Type.Small, c.soft, Modifier.padding(start = 10.dp)) }
                    2 -> k.note?.let { n ->
                        T(n.text, Type.Small, c.soft, Modifier.padding(start = 8.dp).weight(1f, false), lines = 2)
                        if (n.button != null) Quiet(n.button, color = c.accent, onClick = n.act)
                    }
                    3 -> for ((id, name) in SCRIPTS.drop(1)) Box(Modifier.weight(1f).padding(horizontal = 3.dp).press("Translate to $name") { k.convert(id) }.fillMaxWidth().height(36.dp).clip(CircleShape).background(c.leaf), Alignment.Center) { T(name, Type.Strong, OnLeaf, lines = 1) }
                    4 -> Tools(k)
                    5 -> Words(k, o)
                    6 -> T("Lafz never remembers passwords", Type.Small, c.soft, Modifier.padding(start = 8.dp))
                }
            }
        }
        if (!k.secret) Box(Modifier.padding(horizontal = 2.dp), Alignment.Center) {
            Box(Modifier.size(40.dp).clip(CircleShape).background(c.key))
            Talk(k.lafz.speech, k::begin, { leaving = it }, leaf = 28.dp, room = 46.dp, onTap = k::visitVoice)
        }
    }
}

@Composable
private fun RowScope.Words(k: Keyboard, o: Offer) {
    val c = LocalInk.current
    // the best guess in the middle, where the eye is
    val shown = if (o.list.size == 3) listOf(o.list[1], o.list[0], o.list[2]) else o.list
    shown.forEachIndexed { i, w ->
        if (i > 0) Box(Modifier.size(1.dp, 20.dp).background(c.rule))
        val best = w == o.list[0] && o.word.isNotEmpty()
        Box(Modifier.weight(1f).press { k.typist.pick(w) }.fillMaxHeight().padding(horizontal = 4.dp), Alignment.Center) {
            BasicText(w, style = Type.Word.style(if (best && o.replace) c.accent else c.ink, TextAlign.Center).copy(fontWeight = if (best) FontWeight.Medium else FontWeight.Normal), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
private fun Tools(k: Keyboard) {
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), Arrangement.spacedBy(2.dp), Alignment.CenterVertically) {
        Tool(Mark.Smile, "Emoji") { k.mode = Mode.Emoji }
        Tool(Mark.Translate, "Translate", true) { k.tray = Tray.Translate }
        Tool(Mark.Fix, "Fix", true) { k.convert("auto") }
        Tool(Mark.Paste, "Paste") { k.menu(android.R.id.paste) }
        Tool(Mark.Gear, "Settings") { k.settings() }
        Tool(Mark.All, "Select all") { k.menu(android.R.id.selectAll) }
        Tool(Mark.Copy, "Copy") { k.menu(android.R.id.copy) }
    }
}
@Composable
private fun Tool(m: Mark, name: String, named: Boolean = false, onClick: () -> Unit) {
    val c = LocalInk.current
    if (!named) Box(Modifier.press(name, onClick = onClick).size(42.dp), Alignment.Center) { Icon(m, c.ink, 22.dp) }
    else Row(Modifier.press(name, onClick = onClick).height(36.dp).clip(CircleShape).background(c.fn).padding(start = 10.dp, end = 13.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) { Icon(m, c.ink, 18.dp); T(name, Type.Small, c.ink, lines = 1) }
}

/** A small leaf that breathes while a text is worked on. */
@Composable
private fun Busy() {
    var now by remember { mutableLongStateOf(0L) }
    LaunchedEffect(Unit) { while (true) withFrameNanos { now = it / 1_000_000 } }
    val c = LocalInk.current
    androidx.compose.foundation.Canvas(Modifier.padding(start = 8.dp).size(26.dp)) { leaf(center, size.width, c.leaf, OnLeaf, { i -> .2f + .7f * (1 + kotlin.math.sin(now / 120f - i)) / 2 }) }
}

// ---- talking

@Composable
private fun VoicePanel(k: Keyboard, s: Settings, flat: Boolean) {
    val c = LocalInk.current
    val all by k.lafz.speech.phase.collectAsPhase()
    val phase = if (k.mine) all else Phase.Idle
    val live by k.lafz.speech.live.collectAsState()
    var leaving by remember { mutableStateOf(false) }
    val stop = if (s.script == "hindi") "।" else "."
    val head: @Composable (Modifier) -> Unit = { m ->
        AnimatedContent(phase == Phase.Idle, m.fillMaxWidth(), { fadeIn(tween(160)) togetherWith fadeOut(tween(80)) }, contentAlignment = Alignment.TopCenter, label = "head") { idle ->
            if (idle) Column(Modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally) {
                Scripts(s.script, { v -> k.lafz.store.change { it.copy(script = v) } }, Modifier.fillMaxWidth().padding(top = 4.dp))
                Row(Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, Arrangement.Center, Alignment.CenterVertically) {
                    val n = k.note
                    if (n != null) {
                        T(n.text, Type.Small, c.soft, Modifier.weight(1f, false), lines = 2)
                        if (n.button != null) Box(Modifier.press(onClick = n.act).padding(horizontal = 12.dp, vertical = 8.dp)) { T(n.button, Type.Strong, c.accent) }
                    } else T(when (s.script) { "english" -> "Speak any language, it is written in English"; "hindi" -> "Speak any language, it is written in हिन्दी"; "hinglish" -> "Hindi is written in English letters"; else -> "Hold the leaf to talk, or tap it for hands-free" }, Type.Small, c.soft)
                }
            }
            // what is heard, word by word
            else Column(Modifier.fillMaxSize().padding(top = 6.dp, bottom = 4.dp).clip(RoundedCornerShape(16.dp)).background(c.key).padding(16.dp, 10.dp, 16.dp, 8.dp)) {
                when {
                    leaving -> T("Let go to throw it away", Type.Lead, c.clay, Modifier.weight(1f))
                    live.isNotEmpty() -> Live(live, Type.Lead, Modifier.weight(1f).fillMaxWidth())
                    else -> T(if (phase == Phase.Writing) "Writing" else if ((phase as? Phase.Listening)?.byItself == true) "Speak. Your words appear here." else "Speak. Let go to finish, slide left to cancel.", Type.Lead, c.soft, Modifier.weight(1f))
                }
                Waves(phase, k.lafz.speech.levels, Modifier.fillMaxWidth().height(20.dp), 7.dp)
            }
        }
    }
    val talk: @Composable () -> Unit = { Talk(k.lafz.speech, k::begin, { leaving = it }, leaf = 86.dp, room = 104.dp) }
    val comma: @Composable () -> Unit = { Side("Comma", ",") { k.type(",") } }
    val ask: @Composable () -> Unit = { Side("Question mark", "?") { k.type("?") } }
    val foot: @Composable (Boolean) -> Unit = { marks ->
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(5.dp)) {
            Side("Type", null, Mark.Keys, c.fn, shape = CircleShape) { k.toKeys() }
            if (marks) comma()
            SpaceBar(k, Modifier.weight(1f))
            if (marks) ask()
            Side("Full stop", stop) { k.type(stop) }
        }
    }
    val round = Modifier.size(56.dp)
    val left: @Composable () -> Unit = {
        Box(Modifier.width(60.dp), Alignment.Center) {
            if (phase is Phase.Listening) Side("Throw away", null, Mark.Close, c.fn, modifier = round, shape = CircleShape) { k.drop() }
            else if (!flat) Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { comma(); ask() }
        }
    }
    val right: @Composable () -> Unit = {
        Box(Modifier.width(60.dp), Alignment.Center) {
            if (phase is Phase.Listening) { val hand = LocalFeel.current; Side("Finish and write", null, Mark.Check, c.leaf, OnLeaf, round, CircleShape) { hand(Feel.Close); k.lafz.speech.stop() } }
            else Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { Eraser(k); Side(k.actionName, null, k.action ?: Mark.Enter, c.leaf, OnLeaf, shape = CircleShape) { k.enter() } }
        }
    }
    if (!flat) Column(Modifier.fillMaxSize().padding(horizontal = 6.dp)) {
        head(Modifier.weight(1f))
        Row(Modifier.fillMaxWidth().height(104.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) { left(); talk(); right() }
        Spacer(Modifier.height(4.dp))
        foot(false)
        Spacer(Modifier.height(4.dp))
    } else Row(Modifier.fillMaxSize().padding(horizontal = 10.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        // a phone on its side: everything beside each other, so that the text stays in view
        Column(Modifier.weight(1f).fillMaxHeight()) { head(Modifier.weight(1f)); foot(true); Spacer(Modifier.height(4.dp)) }
        left(); talk(); right()
    }
}

private val SIDE = Modifier.size(60.dp, 48.dp)
/** A key of the panels. */
@Composable
private fun Side(label: String, text: String?, mark: Mark? = null, fill: Color = LocalInk.current.key, on: Color = LocalInk.current.ink, modifier: Modifier = SIDE, shape: Shape = RoundedCornerShape(8.dp), onClick: () -> Unit) {
    Box(Modifier.press(label, onClick = onClick).then(modifier).clip(shape).background(fill), Alignment.Center) {
        if (mark != null) Icon(mark, on) else T(text ?: "", Type.Head, on)
    }
}

/** Hold it and it speeds up: letters first, then whole words. */
@Composable
private fun Eraser(k: Keyboard, modifier: Modifier = SIDE) {
    val c = LocalInk.current
    val hand = LocalFeel.current
    val scope = rememberCoroutineScope()
    var down by remember { mutableStateOf(false) }
    Box(modifier.clip(RoundedCornerShape(8.dp)).background(if (down) c.rule else c.fn).semantics {
        role = Role.Button; contentDescription = "Delete"; onClick { k.erase(false); true }
    }.pointerInput(Unit) {
        awaitEachGesture {
            awaitFirstDown().consume()
            down = true; hand(Feel.Key); k.erase(false)
            val job = scope.launch {
                delay(380)
                var n = 0
                while (true) { hand(Feel.Step); if (n < 16) { k.erase(false); delay(maxOf(38L, 80L - n * 4)) } else { k.erase(true); delay(170) }; n++ }
            }
            while (awaitPointerEvent().changes.any { it.pressed }) Unit
            job.cancel(); down = false
        }
    }, Alignment.Center) { Icon(Mark.Back, c.ink) }
}

/** Tap for a space; slide along it to move the cursor, one tick for each letter. */
@Composable
private fun SpaceBar(k: Keyboard, modifier: Modifier) {
    val c = LocalInk.current
    val hand = LocalFeel.current
    var down by remember { mutableStateOf(false) }
    Box(modifier.height(48.dp).clip(RoundedCornerShape(8.dp)).background(if (down) c.rule else c.key).semantics {
        role = Role.Button; contentDescription = "Space"; onClick { k.press(Kind.Space, false); true }
    }.pointerInput(Unit) {
        val letter = 10.dp.toPx()
        awaitEachGesture {
            val f = awaitFirstDown(); f.consume()
            down = true; hand(Feel.Key)
            var x = 0f; var moved = false
            while (true) {
                val e = awaitPointerEvent().changes.firstOrNull { it.id == f.id } ?: break
                if (!e.pressed) break
                x += e.positionChange().x; e.consume()
                while (abs(x) >= if (moved) letter else letter * 1.8f) {
                    val right = x > 0
                    x = if (moved) x + (if (right) -letter else letter) else 0f
                    moved = true
                    if (k.step(right)) hand(Feel.Step)
                }
            }
            down = false
            if (!moved) k.press(Kind.Space, false)
        }
    }, Alignment.Center) { BasicText("space", style = Type.Word.style(c.soft).copy(fontSize = 14.sp)) }
}

// ---- emoji

private val GROUPS = mapOf("Recent" to "🕘", "Smileys" to "😀", "People" to "👋", "Nature" to "🐻", "Food" to "🍎", "Travel" to "🚗", "Activity" to "⚽", "Objects" to "💡", "Symbols" to "❤️", "Flags" to "🏁")
@SuppressLint("StaticFieldLeak")
private var emojis: List<Pair<String, List<String>>>? = null

@Composable
private fun EmojiPanel(k: Keyboard, s: Settings) {
    val c = LocalInk.current
    val ctx = LocalContext.current
    val hand = LocalFeel.current
    val all = remember {
        emojis ?: run {
            val p = android.graphics.Paint()
            ctx.assets.open("emoji.txt").bufferedReader().readLines().map { l -> l.substringBefore('\t') to l.substringAfter('\t').split(' ').filter { p.hasGlyph(it) } }.also { emojis = it }
        }
    }
    val recent = remember { s.emoji } // they stay in place while the user is picking
    val groups = remember { (if (recent.isEmpty()) emptyList() else listOf("Recent" to recent)) + all }
    val starts = remember { groups.runningFold(0) { a, g -> a + g.second.size + 1 } }
    val grid = rememberLazyGridState()
    val scope = rememberCoroutineScope()
    val here by remember { derivedStateOf { starts.indexOfLast { it <= grid.firstVisibleItemIndex }.coerceIn(0, groups.size - 1) } }
    Column(Modifier.fillMaxSize()) {
        LazyVerticalGrid(GridCells.Adaptive(44.dp), Modifier.weight(1f).fillMaxWidth(), grid, PaddingValues(horizontal = 6.dp)) {
            for ((name, list) in groups) {
                item(span = { androidx.compose.foundation.lazy.grid.GridItemSpan(maxLineSpan) }, contentType = 1) { T(name, Type.Small, c.soft, Modifier.padding(start = 8.dp, top = 10.dp, bottom = 2.dp)) }
                items(list, contentType = { 0 }) { e ->
                    Box(Modifier.height(46.dp).clip(RoundedCornerShape(12.dp)).clickable { hand(Feel.Key); k.emoji(e) }, Alignment.Center) { BasicText(e, style = TextStyle(fontSize = 27.sp, color = c.text)) }
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 4.dp), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
            Side("Letters", null, Mark.Keys, c.fn, modifier = Modifier.size(54.dp, 42.dp)) { k.mode = Mode.Keys }
            Row(Modifier.weight(1f)) {
                groups.forEachIndexed { i, g ->
                    Box(Modifier.weight(1f).press(g.first, role = Role.Tab) { scope.launch { grid.scrollToItem(starts[i]) } }.height(42.dp).clip(leafy(14.dp)).background(if (i == here) c.leaf else Color.Transparent), Alignment.Center) { BasicText(GROUPS[g.first] ?: "", style = TextStyle(fontSize = 17.sp)) }
                }
            }
            Eraser(k, Modifier.size(54.dp, 42.dp))
        }
    }
}
