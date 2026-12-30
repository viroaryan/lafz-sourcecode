package app.lafz

/** [Kind.Globe]: the other language, or held the other keyboards. [Kind.Comma]: held, emoji. */
enum class Kind { Char, Shift, Erase, Pages, Globe, Space, Enter, Comma }

/** One key. [w] in tenths of the keyboard's width units. [more]: what a long press offers, first the most likely. */
class Cap(val text: String, val w: Float = 1f, val kind: Kind = Kind.Char, val more: List<String> = emptyList(), val hint: String = "", val say: String = text, val gap: Float = 0f)

/** The pages of keys. All of them have four rows (five with the number row). */
enum class Board { Latin, Hindi, Symbols, More, Pad }
enum class Shift { Off, Once, Lock }

object Layouts {
    private val ACCENTS = mapOf("a" to "@ à á â ä ā", "e" to "3 é è ê ë ē", "i" to "8 í ì î ï ī", "o" to "9 ó ò ô ö ō", "u" to "7 ú ù û ü ū", "n" to "! ñ ṇ", "s" to "# ś ṣ ß", "c" to "' ç")
    private val HINTS = mapOf('a' to "@", 's' to "#", 'd' to "₹", 'f' to "_", 'g' to "&", 'h' to "-", 'j' to "+", 'k' to "(", 'l' to ")", 'z' to "*", 'x' to "\"", 'c' to "'", 'v' to ":", 'b' to ";", 'n' to "!", 'm' to "?")

    private fun letters(s: String, up: Boolean, digits: Boolean): List<Cap> = s.mapIndexed { i, ch ->
        val top = s.length == 10
        val held = if (top) (if (digits) "" else ((i + 1) % 10).toString()) else HINTS[ch].orEmpty()
        val k = ch.toString()
        val more = (listOf(held) + ACCENTS[k].orEmpty().split(' ').drop(1)).filter { it.isNotEmpty() }.map { if (up) it.uppercase() else it }
        Cap(if (up) k.uppercase() else k, more = more, hint = if (top) held else "", say = if (up) "Capital $k" else k)
    }

    private const val H1 = "ौ ै ा ी ू ब ह ग द ज ड"; private const val H1S = "औ ऐ आ ई ऊ भ ङ घ ध झ ढ"
    private const val H2 = "ो े ् ि ु प र क त च ट"; private const val H2S = "ओ ए अ इ उ फ ऋ ख थ छ ठ"
    private const val H3 = "ं म न व ल स य श"; private const val H3S = "ँ ़ ण ञ ळ ष ृ क्ष"
    /** A vowel sign needs a letter before it; without one its key is the vowel itself. */
    private val OWN = mapOf("ा" to "आ", "ि" to "इ", "ी" to "ई", "ु" to "उ", "ू" to "ऊ", "े" to "ए", "ै" to "ऐ", "ो" to "ओ", "ौ" to "औ", "ृ" to "ऋ", "्" to "अ", "ॉ" to "ऑ")
    private val SIGN = OWN.entries.associate { (a, b) -> b to a }
    private val HMORE = mapOf("ा" to "ॉ ऑ", "े" to "ॅ ऍ", "ब" to "भ", "ह" to "ः", "ग" to "घ ग़", "द" to "ध द्व", "ज" to "झ ज्ञ ज़", "ड" to "ड़ ढ ढ़ ङ", "प" to "फ फ़", "र" to "ृ र् ्र ऋ", "क" to "ख क्ष क़ ख़", "त" to "थ त्र", "च" to "छ", "ट" to "ठ",
        "ं" to "ँ ः ऽ", "म" to "़ ॐ", "न" to "ण ञ ङ", "व" to "ब", "ल" to "ळ", "स" to "ष श", "य" to "ये", "श" to "ष श्र", "्" to "् अ", "ढ" to "ढ़", "फ" to "फ़", "ख" to "ख़", "झ" to "ज़")
    private fun hindi(s: String, other: String, own: Boolean): List<Cap> {
        val o = other.split(' ')
        return s.split(' ').mapIndexed { i, k ->
            val t = if (own) OWN[k] ?: k else k
            val more = (listOfNotNull(SIGN[t].takeIf { own }) + HMORE[k].orEmpty().split(' ') + o[i]).filter { it.isNotEmpty() && it != t }.distinct()
            Cap(t, more = more)
        }
    }
    private fun row(s: String) = s.split(' ').map { Cap(it, more = SYM[it].orEmpty().split(' ').filter(String::isNotEmpty)) }
    private val SYM = mapOf("1" to "१ ¹ ½ ¼", "2" to "२ ² ⅔", "3" to "३ ³ ¾", "4" to "४", "5" to "५", "6" to "६", "7" to "७", "8" to "८", "9" to "९", "0" to "० °", "₹" to "$ € £ ¥", "-" to "– — ·", "(" to "[ { <", ")" to "] } >", "\"" to "“ ” «", "'" to "‘ ’", "!" to "¡", "?" to "¿", "/" to "\\ ÷", "*" to "★ • ×", "+" to "±", "&" to "§", "." to "…", "=" to "≈ ≠", "%" to "‰")

    fun rows(b: Board, shift: Shift, own: Boolean, hindi: Boolean, roman: Boolean, numbers: Boolean): List<List<Cap>> {
        val up = shift != Shift.Off
        val digits = row("1 2 3 4 5 6 7 8 9 0")
        val shiftKey = Cap("", 1.5f, Kind.Shift, say = "Shift")
        val erase = Cap("", 1.5f, Kind.Erase, say = "Delete")
        val stop = if (hindi) Cap("।", more = listOf(".", "?", "!", ",", ":", "॥")) else Cap(".", more = listOf("?", "!", ",", ":", ";", "'", "…"))
        fun bottom(page: String) = listOf(
            Cap(page, 1.5f, Kind.Pages, say = if (page == "ABC") "Letters" else "Symbols"), Cap(",", 1f, Kind.Comma, say = "Comma"), Cap("", 1f, Kind.Globe, say = if (hindi) "Type English" else "Type Hindi"),
            Cap(if (hindi) (if (roman) "हिन्दी (abc)" else "हिन्दी") else "English", 4f, Kind.Space, say = "Space"), Cap(stop.text, 1f, more = stop.more, say = "Full stop"), Cap("", 1.5f, Kind.Enter, say = "Enter"),
        )
        val main = when (b) {
            Board.Latin -> listOf(letters("qwertyuiop", up, numbers), letters("asdfghjkl", up, numbers).mapIndexed { i, c -> if (i == 0) Cap(c.text, 1f, c.kind, c.more, c.hint, c.say, .5f) else c }, listOf(shiftKey) + letters("zxcvbnm", up, numbers) + erase, bottom("?123"))
            Board.Hindi -> listOf(hindi(if (up) H1S else H1, if (up) H1 else H1S, own), hindi(if (up) H2S else H2, if (up) H2 else H2S, own), listOf(shiftKey) + hindi(if (up) H3S else H3, if (up) H3 else H3S, false) + erase, bottom("?123"))
            Board.Symbols -> listOf(digits, row("@ # ₹ _ & - + ( ) /"), listOf(Cap("=\\<", 1.5f, Kind.Shift, say = "More symbols")) + row("* \" ' : ; ! ?") + erase, bottom("ABC"))
            Board.More -> listOf(row("~ ` | • √ π ÷ × § ∆"), row("$ € £ ^ ° = { } \\ %"), listOf(Cap("?123", 1.5f, Kind.Shift, say = "Symbols")) + row("© ® ™ ✓ [ ] …") + erase, bottom("ABC"))
            Board.Pad -> return listOf(
                listOf(Cap("+", .8f)) + row3("1 2 3") + Cap("-", .8f), listOf(Cap("*", .8f)) + row3("4 5 6") + Cap("", .8f, Kind.Space, say = "Space"),
                listOf(Cap("#", .8f)) + row3("7 8 9") + Cap("", .8f, Kind.Erase, say = "Delete"), listOf(Cap("", .8f, Kind.Globe, say = "Other keyboard"), Cap(","), Cap("0", more = listOf("+")), Cap("."), Cap("", .8f, Kind.Enter, say = "Enter")),
            )
        }
        return if (numbers && (b == Board.Latin || b == Board.Hindi)) listOf(digits) + main else main
    }
    private fun row3(s: String) = s.split(' ').map { Cap(it) }
}
