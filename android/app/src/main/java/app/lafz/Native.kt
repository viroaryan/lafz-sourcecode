package app.lafz

/** The Rust engine (mobile/src/lib.rs). The first group is called from one thread, the rest from any. */
object Native {
    init { System.loadLibrary("lafz") }
    external fun load(dir: String, threads: Int)
    external fun start(want: String)
    external fun push(pcm: FloatArray, n: Int)
    /** The words so far, or null when there is nothing new. */
    external fun glance(want: String): String?
    external fun finish(want: String): String
    external fun cancel()

    external fun ready(dir: String)
    external fun warm(want: String)
    external fun write(raw: String, want: String): String
    external fun convert(typed: String, want: String): String
    external fun suggest(before: String, typed: String, hindi: Boolean): String
    external fun glide(before: String, path: FloatArray): String
    external fun known(word: String): Boolean
    external fun learn(word: String, times: Int)
}
