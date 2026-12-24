package app.prometheus.phone

import android.Manifest.permission.CAMERA
import android.content.ContentValues
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore.Downloads
import android.webkit.CookieManager
import android.webkit.MimeTypeMap
import android.webkit.ValueCallback
import android.webkit.WebChromeClient.FileChooserParams
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.GetMultipleContents
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia.ImageOnly
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.activity.result.contract.ActivityResultContracts.TakePicture
import androidx.core.content.FileProvider
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

/** What the person adds to a message: photos, pictures and files of this phone. Made while the screen is made. */
class Picker(private val screen: ComponentActivity) {
    private var waiting: ValueCallback<Array<Uri>>? = null
    private var photo: Uri? = null

    private val pictures = screen.registerForActivityResult(PickMultipleVisualMedia()) { give(it) }
    private val files = screen.registerForActivityResult(GetMultipleContents()) { give(it) }
    private val camera = screen.registerForActivityResult(TakePicture()) { taken -> give(listOfNotNull(photo.takeIf { taken })) }
    private val allowed = screen.registerForActivityResult(RequestPermission()) { if (it) takePhoto() else give(emptyList()) }

    fun open(wanted: FileChooserParams, answer: ValueCallback<Array<Uri>>) {
        give(emptyList())
        waiting = answer
        when {
            // an app that may use the camera at all has to ask before it can use the camera app
            wanted.isCaptureEnabled -> if (screen.checkSelfPermission(CAMERA) == PERMISSION_GRANTED) takePhoto() else allowed.launch(CAMERA)
            wanted.acceptTypes.any { it.startsWith("image/") } -> pictures.launch(PickVisualMediaRequest(ImageOnly))
            else -> files.launch("*/*")
        }
    }

    /** The page waits for an answer each time, also when nothing was chosen. */
    private fun give(chosen: List<Uri>) {
        waiting?.onReceiveValue(chosen.toTypedArray())
        waiting = null
    }

    private fun takePhoto() {
        val folder = File(screen.cacheDir, "photos").apply { mkdirs() }
        // those of earlier messages are on the PC by now
        folder.listFiles()?.filter { it.lastModified() < System.currentTimeMillis() - HOUR }?.forEach { it.delete() }
        photo = FileProvider.getUriForFile(screen, "${screen.packageName}.photos", File(folder, "photo-${System.currentTimeMillis()}.jpg"))
        try {
            camera.launch(photo!!)
        } catch (_: RuntimeException) {
            // there is no camera app
            say(screen, screen.getString(R.string.nothing_opens))
            give(emptyList())
        }
    }

    private companion object {
        const val HOUR = 3_600_000L
    }
}

/** Puts files into the downloads of this phone. */
class Saver(private val screen: ComponentActivity) {
    fun text(name: String, text: String) = save(name) { text.byteInputStream() }

    /** A file from the PC, asked for with the key that the web view has. */
    fun download(address: String, about: String?) {
        val name = nameIn(about)
        say(screen, screen.getString(R.string.saving, name))
        save(name) {
            val ask = URL(address).openConnection() as HttpURLConnection
            ask.setRequestProperty("Cookie", CookieManager.getInstance().getCookie(address))
            if (ask.responseCode != 200) throw IOException("${ask.responseCode}")
            ask.inputStream
        }
    }

    private fun save(name: String, open: () -> InputStream) {
        val files = screen.contentResolver
        thread {
            val kind = MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase()) ?: "application/octet-stream"
            val about = ContentValues().apply {
                put(Downloads.DISPLAY_NAME, name)
                put(Downloads.MIME_TYPE, kind)
                put(Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
                put(Downloads.IS_PENDING, 1)
            }
            var place: Uri? = null
            val saved = try {
                val from = open()
                place = files.insert(Downloads.EXTERNAL_CONTENT_URI, about) ?: throw IOException()
                from.use { files.openOutputStream(place)!!.use(it::copyTo) }
                files.update(place, ContentValues().apply { put(Downloads.IS_PENDING, 0) }, null, null) == 1
            } catch (_: Exception) {
                false
            }
            // half a file is worse than none
            if (!saved) place?.let { files.delete(it, null, null) }
            screen.runOnUiThread { say(screen, screen.getString(if (saved) R.string.saved else R.string.not_saved, name)) }
        }
    }
}

/** The name in "attachment; filename*=UTF-8''name", which is how the PC writes it. */
fun nameIn(about: String?): String {
    val name = about?.substringAfter("filename*=UTF-8''", "").orEmpty().substringBefore(';')
    return Uri.decode(name).replace(Regex("[/\\\\\\p{Cntrl}]"), "-").ifBlank { "Prometheus" }
}

fun say(screen: ComponentActivity, words: String) = Toast.makeText(screen, words, Toast.LENGTH_LONG).show()
