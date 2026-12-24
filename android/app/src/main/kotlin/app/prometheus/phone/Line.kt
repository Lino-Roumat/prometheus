package app.prometheus.phone

import android.content.Context
import android.util.Base64
import androidx.core.content.edit

/** The line to the PC. It is written in Rust, see android/line/src/lib.rs, where each function is explained. */
object Line {
    init {
        System.loadLibrary("prometheus_app")
    }

    external fun open(app: Context, secret: ByteArray, port: Int): Int
    external fun goTo(place: String?)
    external fun moved()
    external fun afresh()
    external fun secret(): ByteArray
    external fun read(scanned: String): Array<String>?
}

/** What the app remembers: its own secret, where the PC is, and the port of the line on this phone. */
class Kept(context: Context) {
    private val all = context.getSharedPreferences("line", Context.MODE_PRIVATE)

    /** The same for as long as the app is installed: the PC knows the phone by it. */
    val secret: ByteArray by lazy {
        all.getString("secret", null)?.let { Base64.decode(it, Base64.NO_WRAP) } ?: Line.secret().also {
            all.edit(commit = true) { putString("secret", Base64.encodeToString(it, Base64.NO_WRAP)) }
        }
    }

    /** The web view keeps what it knows by address, and the port is a part of that. */
    var port: Int
        get() = all.getInt("port", 0)
        set(new) = all.edit { putInt("port", new) }

    var place: String?
        get() = all.getString("place", null)
        set(new) = all.edit { putString("place", new) }
}
