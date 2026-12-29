package app.lafz

import android.app.Activity
import android.os.Bundle
import android.text.InputType
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.LinearLayout

/** Test builds only: text boxes of every kind, to try the keyboard in. */
class TryActivity : Activity() {
    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(40, 160, 40, 0) }
        fun box(name: String, type: Int, ime: Int = 0) = col.addView(EditText(this).apply { hint = name; contentDescription = name; inputType = type; imeOptions = ime; setOnEditorActionListener { v, _, e -> if (e == null) { v.hint = "sent"; v.text = "" }; e == null } })
        box("notes", InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE)
        box("chat", InputType.TYPE_CLASS_TEXT, EditorInfo.IME_ACTION_SEND)
        box("password", InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
        box("number", InputType.TYPE_CLASS_NUMBER)
        box("private", InputType.TYPE_CLASS_TEXT, EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING)
        setContentView(col)
    }
}
