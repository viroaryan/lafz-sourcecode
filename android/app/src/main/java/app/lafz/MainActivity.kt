package app.lafz

import android.Manifest
import android.content.ComponentName
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.os.SystemClock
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
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** How far the phone is set up for Lafz. [bubble]: it runs. [stuck]: it is turned on, but the phone does not run it. */
data class Ready(val mic: Boolean = false, val on: Boolean = false, val chosen: Boolean = false, val bubble: Boolean = false, val stuck: Boolean = false) {
    /** What is missing for the way the user wants to use Lafz; null when nothing is. */
    fun missing(s: Settings): String? = when {
        !mic -> "Lafz can't hear you yet. It needs the microphone."
        s.keys != false && !on -> "The Lafz keyboard is not turned on yet."
        s.keys != false && !chosen -> "The Lafz keyboard is on, but another one is in use."
        s.bubble && stuck -> "The phone has stopped the bubble."
        s.bubble && !bubble -> "The bubble is not turned on yet."
        else -> null
    }
}

class MainActivity : ComponentActivity() {
    var ready by mutableStateOf(Ready()); private set
    private val ask = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        look()
        // refused for good: only the phone's own settings can change it now
        if (!ok && !shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO)) about()
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        look()
        // what is turned on elsewhere, in windows of the system, shows here at once
        lifecycleScope.launch { repeatOnLifecycle(Lifecycle.State.STARTED) { while (true) { look(); delay(500) } } }
        lafz.speech.warm()
        setContent { Look(lafz) {
            val dark = LocalInk.current.dark
            LaunchedEffect(dark) { (if (dark) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, 0x55000000)).let { enableEdgeToEdge(it, it) } }
            Lafz(this)
        } }
    }
    override fun onWindowFocusChanged(has: Boolean) { super.onWindowFocusChanged(has); if (has) look() }
    override fun onStop() { super.onStop(); if (lafz.speech.owner === this && lafz.speech.phase.value is Phase.Listening) lafz.speech.stop() }

    fun look() {
        val im = getSystemService(InputMethodManager::class.java)
        val listed = Bubble.on || Bubble.listed(this); val now = SystemClock.uptimeMillis()
        // the phone takes a moment to start a service that was just turned on
        if (!listed || Bubble.on) waited = 0 else if (waited == 0L) waited = now
        ready = Ready(lafz.speech.allowed, im.enabledInputMethodList.any { it.packageName == packageName },
            Secure.getString(contentResolver, Secure.DEFAULT_INPUT_METHOD).orEmpty().startsWith("$packageName/"), Bubble.on, waited > 0 && now - waited > 5000)
        val s = lafz.store.settings.value
        if (!listed && s.served) lafz.store.change { it.copy(served = false) }
        // from a version that did not ask: what is on is what is wanted
        if (s.keys == null && s.setupDone) lafz.store.change { it.copy(keys = ready.on || !listed, bubble = it.bubble && listed) }
    }
    private var waited = 0L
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
