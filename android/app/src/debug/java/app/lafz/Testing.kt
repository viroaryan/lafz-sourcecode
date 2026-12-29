package app.lafz

import android.content.Context
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** In debug builds, files/say.pcm (16 kHz, 16-bit, mono) is spoken into the app instead of the microphone. */
fun testSource(ctx: Context): Source? {
    val f = File(ctx.filesDir, "say.pcm")
    if (!f.exists()) return null
    val x = ByteBuffer.wrap(f.readBytes()).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer()
    val t = System.nanoTime()
    var sent = 0L
    return object : Source {
        override fun read(to: FloatArray): Int {
            for (i in to.indices) to[i] = if (x.hasRemaining()) x.get() / 32768f else 0f
            sent += to.size
            val due = t + sent * 1_000_000_000 / RATE - System.nanoTime()
            if (due > 0) Thread.sleep(due / 1_000_000, (due % 1_000_000).toInt())
            return to.size
        }
        override fun close() {}
    }
}
