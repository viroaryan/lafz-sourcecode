package app.lafz

import android.Manifest
import android.content.ComponentName
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.provider.Settings.ACTION_ACCESSIBILITY_SETTINGS
import android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS
import android.provider.Settings.ACTION_INPUT_METHOD_SETTINGS
import android.provider.Settings.Secure
import android.view.inputmethod.InputMethodManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** How far the phone is set up for Lafz. */
data class Ready(val mic: Boolean, val on: Boolean, val chosen: Boolean, val bubble: Boolean) { val all get() = mic && (on && chosen || bubble) }

class MainActivity : ComponentActivity() {
    var ready by mutableStateOf(Ready(false, false, false, false)); private set
    private val ask = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        look()
        // refused for good: only the phone's own settings can change it now
        if (!ok && !shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO)) about()
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        look()
        lafz.speech.warm()
        setContent { Look(lafz) {
            val dark = LocalInk.current.dark
            LaunchedEffect(dark) { (if (dark) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, 0x55000000)).let { enableEdgeToEdge(it, it) } }
            Lafz(this)
        } }
    }
    override fun onWindowFocusChanged(has: Boolean) { super.onWindowFocusChanged(has); if (has) look() }
    override fun onStop() { super.onStop(); if (lafz.speech.phase.value is Phase.Listening) lafz.speech.stop() }

    fun look() {
        val im = getSystemService(InputMethodManager::class.java)
        ready = Ready(lafz.speech.allowed, im.enabledInputMethodList.any { it.packageName == packageName },
            Secure.getString(contentResolver, Secure.DEFAULT_INPUT_METHOD).orEmpty().startsWith("$packageName/"),
            Bubble.on || Secure.getString(contentResolver, Secure.ENABLED_ACCESSIBILITY_SERVICES).orEmpty().split(':').any { ComponentName.unflattenFromString(it) == ComponentName(this, Bubble::class.java) })
    }
    fun allowMic() = ask.launch(Manifest.permission.RECORD_AUDIO)
    fun turnOn() = startActivity(Intent(ACTION_INPUT_METHOD_SETTINGS))
    fun choose() = getSystemService(InputMethodManager::class.java).showInputMethodPicker()
    fun about() = startActivity(Intent(ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))
    /** The list of accessibility services, with Lafz marked where the phone can do that. */
    fun turnOnBubble() {
        val me = ComponentName(this, Bubble::class.java).flattenToString()
        startActivity(Intent(ACTION_ACCESSIBILITY_SETTINGS).putExtra(":settings:fragment_args_key", me).putExtra(":settings:show_fragment_args", Bundle().apply { putString(":settings:fragment_args_key", me) }))
    }
}
