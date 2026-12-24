package app.prometheus.phone

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.net.ConnectivityManager
import android.net.Network
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.provider.Settings.Global
import android.view.View
import android.view.ViewTreeObserver
import android.webkit.CookieManager
import android.webkit.RenderProcessGoneDetail
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.activity.addCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.graphics.toColorInt
import androidx.core.net.toUri
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updatePadding
import androidx.webkit.WebViewAssetLoader
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.json.JSONObject

/** The page that comes with the app, for when there is no PC to show, see src/phone/start.tsx. */
private const val START = "https://${WebViewAssetLoader.DEFAULT_DOMAIN}/start/start.html"
/** How long the first page gets before the phone shows it as far as it is. */
private const val PATIENCE = 3000L
/** After this long in another app the line is called again. */
private const val SLEPT = 10_000L

/** The one screen of the app: the Prometheus on the PC, in a web view that can reach nothing else. */
class Screen : ComponentActivity() {
    private val kept by lazy { Kept(applicationContext) }
    private val picker = Picker(this)
    private val saver = Saver(this)
    private val scan = registerForActivityResult(Scanner.Scan) { link -> link?.let(::link) }

    private lateinit var paper: FrameLayout
    private lateinit var web: WebView
    /** Where the screens of the PC are, on this phone. */
    private lateinit var pc: String
    /** The code that was just scanned, until the PC answered. */
    private var code: String? = null
    /** The way back doesn't lead to pages before this one. */
    private var first = true
    private var drawn = false
    /** Unknown until the first page said so. */
    private var darkPage: Boolean? = null
    private var left = 0L

    private val network = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) = Line.moved()
        override fun onLost(network: Network) = Line.moved()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val port = Line.open(applicationContext, kept.secret, kept.port)
        kept.port = port
        pc = "http://127.0.0.1:$port"
        paper = FrameLayout(this)
        ViewCompat.setOnApplyWindowInsetsListener(paper) { _, insets ->
            val around = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime())
            paper.updatePadding(around.left, around.top, around.right, around.bottom)
            WindowInsetsCompat.CONSUMED
        }
        setContentView(paper)
        holdUntilDrawn()
        makeWeb()
        onBackPressedDispatcher.addCallback { if (web.canGoBack()) web.goBack() else moveTaskToBack(true) }
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(network)
        if (!handed(intent) && savedInstanceState?.let(web::restoreState) == null) open()
    }

    /** Only the app that is being tried takes a code this way. */
    private fun handed(intent: Intent): Boolean {
        val link = intent.takeIf { BuildConfig.DEBUG }?.getStringExtra("scanned")?.let(Link::of) ?: return false
        link(link)
        return true
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handed(intent)
    }

    override fun onStart() {
        super.onStart()
        if (left > 0 && SystemClock.elapsedRealtime() - left > SLEPT) Line.afresh()
        web.onResume()
    }

    override fun onStop() {
        super.onStop()
        left = SystemClock.elapsedRealtime()
        web.onPause()
        CookieManager.getInstance().flush()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        web.saveState(outState)
    }

    override fun onDestroy() {
        super.onDestroy()
        getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(network)
        paper.removeAllViews()
        web.destroy()
    }

    /**
     * The phone became dark or light. The web view asks the theme which it is, and the theme only changes when it is set
     * again. Not every version may ask by itself, but each asks when one of its settings changes.
     */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        theme.applyStyle(R.style.Prometheus, true)
        val same = web.settings.minimumLogicalFontSize
        web.settings.minimumLogicalFontSize = same + 1
        web.settings.minimumLogicalFontSize = same
        // the bars follow the page, which may have a look of its own, and not the phone
        paper.post(::bars)
    }

    // ---- which page is shown

    private fun link(link: Link) {
        kept.place = link.place
        code = link.code
        open()
    }

    private fun open() {
        val place = kept.place ?: return start("")
        Line.goTo(place)
        // the part after "?" makes it another page than the one that is open, so that it is read again
        val with = code?.let { "?${System.currentTimeMillis()}#pair=$it" }.orEmpty()
        first = true
        web.loadUrl("$pc/$with")
    }

    private fun start(why: String) {
        first = true
        web.loadUrl("$START?${System.currentTimeMillis()}$why")
    }

    /** The PC gave no page: it did not answer, or it doesn't let this phone in. */
    private fun noPage(refused: Boolean) = start(if (!refused) "#away" else if (code != null) "#old" else "#unknown")

    // ---- the web view

    @SuppressLint("SetJavaScriptEnabled")
    private fun makeWeb() {
        // the tests look inside the app that is being tried, nobody inside the published one
        WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        web = WebView(this)
        web.setBackgroundColor(Color.TRANSPARENT)
        web.overScrollMode = View.OVER_SCROLL_NEVER
        web.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowContentAccess = false
            allowFileAccess = false
            setSupportZoom(false)
            userAgentString += " PrometheusApp/${BuildConfig.VERSION_NAME} (${Uri.encode(nameOfPhone())})"
        }
        val own = WebViewAssetLoader.Builder().addPathHandler("/", WebViewAssetLoader.AssetsPathHandler(this)).build()
        val seal = Seal(pc, own)
        seal.closeWorkers()
        seal.closeRest()
        web.webViewClient = Client(seal)
        web.webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(web: WebView, answer: ValueCallback<Array<Uri>>, wanted: FileChooserParams): Boolean {
                picker.open(wanted, answer)
                return true
            }
        }
        paper.addView(web, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
        web.setDownloadListener { address, _, about, _, _ -> if (address.startsWith("$pc/")) saver.download(address, about) }
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) return say(this, getString(R.string.old_web_view))
        // pages that models write have no address of their own, so they can't call this
        WebViewCompat.addWebMessageListener(web, "prometheusApp", setOf(pc, "https://${WebViewAssetLoader.DEFAULT_DOMAIN}")) { _, wish, _, whole, _ ->
            if (whole) wish.data?.let { grant(JSONObject(it)) }
        }
    }

    /** What a page may ask of the app, see src/phone/app.ts. */
    private fun grant(wish: JSONObject) {
        when (wish.getString("do")) {
            "scan" -> scan.launch(Unit)
            "again" -> open()
            "keep" -> CookieManager.getInstance().flush()
            "forget" -> forget()
            "look" -> look(wish.getString("paper"), wish.getBoolean("dark"))
            "open" -> outside(wish.getString("url").toUri())
            "save" -> saver.text(wish.getString("name"), wish.getString("text"))
        }
    }

    private fun forget() {
        kept.place = null
        code = null
        Line.goTo(null)
        CookieManager.getInstance().removeAllCookies(null)
        WebStorage.getInstance().deleteAllData()
        start("")
    }

    private fun look(colour: String, dark: Boolean) {
        paper.setBackgroundColor(colour.trim().toColorInt())
        darkPage = dark
        bars()
        drawn = true
        paper.invalidate()
    }

    private fun bars() = WindowCompat.getInsetsController(window, paper).run {
        val light = !(darkPage ?: return)
        isAppearanceLightStatusBars = light
        isAppearanceLightNavigationBars = light
    }

    private fun outside(address: Uri) {
        if (address.scheme !in listOf("https", "http", "mailto")) return
        try {
            startActivity(Intent(Intent.ACTION_VIEW, address).addCategory(Intent.CATEGORY_BROWSABLE))
        } catch (_: ActivityNotFoundException) {
            say(this, getString(R.string.nothing_opens))
        }
    }

    /** What the person calls it, such as "Pixel 8". */
    private fun nameOfPhone() = Global.getString(contentResolver, Global.DEVICE_NAME)?.ifBlank { null } ?: Build.MODEL

    /** Goes from the icon to the first page without an empty one in between. */
    private fun holdUntilDrawn() {
        val until = SystemClock.uptimeMillis() + PATIENCE
        paper.viewTreeObserver.addOnPreDrawListener(object : ViewTreeObserver.OnPreDrawListener {
            override fun onPreDraw(): Boolean {
                if (!drawn && SystemClock.uptimeMillis() < until) return false
                paper.viewTreeObserver.removeOnPreDrawListener(this)
                return true
            }
        })
        paper.postDelayed(paper::invalidate, PATIENCE)
    }

    private inner class Client(private val seal: Seal) : WebViewClient() {
        override fun shouldInterceptRequest(web: WebView, request: WebResourceRequest) = seal.answer(request)

        /** Links lead to the browser. Nothing in a page of a model leads anywhere. */
        override fun shouldOverrideUrlLoading(web: WebView, request: WebResourceRequest): Boolean {
            if (request.url.toString().startsWith("$pc/")) return false
            if (request.isForMainFrame && request.hasGesture()) outside(request.url)
            return true
        }

        override fun onPageFinished(web: WebView, address: String) {
            if (first) web.clearHistory()
            first = false
            // it opened, so the code was used, or shown to be too old
            if (address.startsWith(pc)) code = null
        }

        override fun onReceivedHttpError(web: WebView, request: WebResourceRequest, answer: WebResourceResponse) {
            if (request.isForMainFrame && answer.statusCode != 403) noPage(refused = answer.statusCode == 401)
        }

        override fun onReceivedError(web: WebView, request: WebResourceRequest, error: WebResourceError) {
            if (request.isForMainFrame && request.url.toString().startsWith(pc)) noPage(refused = false)
        }

        /** Android takes the memory of pages nobody looks at. The page is made again, where the person was. */
        override fun onRenderProcessGone(web: WebView, about: RenderProcessGoneDetail): Boolean {
            recreate()
            return true
        }
    }
}
