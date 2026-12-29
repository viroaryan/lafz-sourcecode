package app.lafz

import android.app.Application
import android.content.Context

class Lafz : Application() {
    val store by lazy { Store(this) }
    val speech by lazy { Speech(this, store) }
    val haptics by lazy { Haptics(this, store) }
}
val Context.lafz get() = applicationContext as Lafz
