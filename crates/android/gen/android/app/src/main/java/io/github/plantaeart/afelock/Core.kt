package io.github.plantaeart.afelock

/** The Rust side: the same library the screens run in. */
object Core {
  init {
    System.loadLibrary("afe_lock_android")
  }

  /** A question in JSON, the answer in JSON. */
  external fun call(call: String): String
}
