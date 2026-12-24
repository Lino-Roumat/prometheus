package app.prometheus.phone

import android.Manifest.permission.CAMERA
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.util.AttributeSet
import android.util.Size
import android.view.View
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.isVisible
import androidx.core.view.updatePadding
import java.util.concurrent.Executors

/** What a code of Prometheus says. */
data class Link(val place: String, val code: String) {
    companion object {
        fun of(scanned: String) = Line.read(scanned)?.let { (place, code) -> Link(place, code) }
    }
}

/** Shows what the camera sees until it finds the code of a PC. */
class Scanner : ComponentActivity() {
    private lateinit var words: TextView
    private lateinit var allow: View
    private val looking = Executors.newSingleThreadExecutor()
    private val codes = Codes()
    private var asked = false

    private val permission = registerForActivityResult(RequestPermission()) { yes ->
        asked = true
        if (yes) look() else refused()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
        setContentView(R.layout.scanner)
        words = findViewById(R.id.words)
        allow = findViewById(R.id.allow)
        findViewById<View>(R.id.close).setOnClickListener { finish() }
        allow.setOnClickListener {
            // once refused for good, Android doesn't ask again, and only its settings help
            if (!asked || shouldShowRequestPermissionRationale(CAMERA)) permission.launch(CAMERA)
            else startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
        }
        ViewCompat.setOnApplyWindowInsetsListener(findViewById(R.id.over)) { over, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
            over.updatePadding(bars.left, bars.top, bars.right, bars.bottom)
            insets
        }
        if (!mayLook()) permission.launch(CAMERA)
    }

    /** Also after the person allowed it in the settings of the phone. */
    override fun onStart() {
        super.onStart()
        if (mayLook()) look()
    }

    override fun onDestroy() {
        super.onDestroy()
        looking.shutdown()
    }

    private fun mayLook() = checkSelfPermission(CAMERA) == PERMISSION_GRANTED

    private fun refused() {
        words.setText(R.string.scan_allow)
        allow.isVisible = true
    }

    private fun look() {
        words.setText(R.string.scan_point)
        allow.isVisible = false
        val camera = ProcessCameraProvider.getInstance(this)
        camera.addListener({
            val seen = Preview.Builder().build().apply { surfaceProvider = findViewById<PreviewView>(R.id.seen).surfaceProvider }
            // the code is full of small squares, so the default of 640 by 480 would need the phone very close
            val fine = ResolutionSelector.Builder().setResolutionStrategy(ResolutionStrategy(Size(1280, 720), ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER)).build()
            val search = ImageAnalysis.Builder().setResolutionSelector(fine).build().apply { setAnalyzer(looking, ::search) }
            try {
                camera.get().unbindAll()
                camera.get().bindToLifecycle(this, CameraSelector.DEFAULT_BACK_CAMERA, seen, search)
            } catch (_: Exception) {
                words.setText(R.string.scan_none)
            }
        }, mainExecutor)
    }

    private fun search(image: ImageProxy) = image.use {
        // the first of the three parts is how bright it is, the other two are the colours
        val bright = image.planes[0]
        val points = ByteArray(bright.buffer.remaining()).also(bright.buffer::get)
        codes.find(points, bright.rowStride, image.width, image.height)?.let { scanned ->
            val link = Link.of(scanned)
            runOnUiThread { if (link == null) words.setText(R.string.scan_other) else found(link) }
        }
    }

    private fun found(link: Link) {
        if (isFinishing) return
        setResult(Activity.RESULT_OK, Intent().putExtra("place", link.place).putExtra("code", link.code))
        finish()
    }

    /** Opens the scanner and gives back what it found, or null when the person closed it. */
    object Scan : ActivityResultContract<Unit, Link?>() {
        override fun createIntent(context: Context, input: Unit) = Intent(context, Scanner::class.java)
        override fun parseResult(resultCode: Int, intent: Intent?): Link? {
            return Link(intent?.getStringExtra("place") ?: return null, intent.getStringExtra("code") ?: return null)
        }
    }
}

/** Dark all around, clear in the middle, with the corners in the colour of Nano. */
class Window(context: Context, set: AttributeSet?) : View(context, set) {
    private val one = resources.displayMetrics.density
    private val shade = Paint().apply { color = Color.argb(150, 0, 0, 0) }
    private val corner = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = context.getColor(R.color.nano)
        style = Paint.Style.STROKE
        strokeWidth = 4 * one
    }
    private val around = Path()
    private val corners = Path()

    override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
        val side = minOf(width, height) * .7f
        val left = (width - side) / 2
        val top = (height - side) * .42f
        val (right, bottom) = left + side to top + side
        val arm = 28 * one
        around.rewind()
        around.fillType = Path.FillType.EVEN_ODD
        around.addRect(0f, 0f, width.toFloat(), height.toFloat(), Path.Direction.CW)
        around.addRect(left, top, right, bottom, Path.Direction.CW)
        corners.rewind()
        for ((x, y, by) in listOf(Triple(left, top, 1 to 1), Triple(right, top, -1 to 1), Triple(right, bottom, -1 to -1), Triple(left, bottom, 1 to -1))) {
            corners.moveTo(x + arm * by.first, y)
            corners.lineTo(x, y)
            corners.lineTo(x, y + arm * by.second)
        }
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawPath(around, shade)
        canvas.drawPath(corners, corner)
    }
}
