package app.prometheus.phone

import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import androidx.webkit.ProxyConfig
import androidx.webkit.ProxyController
import androidx.webkit.ServiceWorkerClientCompat
import androidx.webkit.ServiceWorkerControllerCompat
import androidx.webkit.WebViewAssetLoader
import androidx.webkit.WebViewFeature

/**
 * The web view of this app shows the PC and nothing else, so everything else is refused. This is one more
 * wall around the pages that models write, after those of the PC, see phone/src/seal.rs.
 */
class Seal(private val pc: String, private val own: WebViewAssetLoader) {
    /** The answer for this address, or null when it may be asked for. */
    fun answer(request: WebResourceRequest): WebResourceResponse? {
        val at = request.url
        if ("${at.scheme}://${at.host}:${at.port}" == pc) return null
        return own.shouldInterceptRequest(at) ?: WebResourceResponse("text/plain", "utf-8", 403, "Refused", emptyMap(), null)
    }

    /** What the screens keep for when the PC is away is fetched by a worker, which has a door of its own. */
    fun closeWorkers() {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.SERVICE_WORKER_BASIC_USAGE) ||
            !WebViewFeature.isFeatureSupported(WebViewFeature.SERVICE_WORKER_SHOULD_INTERCEPT_REQUEST)
        ) return
        ServiceWorkerControllerCompat.getInstance().setServiceWorkerClient(object : ServiceWorkerClientCompat() {
            override fun shouldInterceptRequest(request: WebResourceRequest) = answer(request)
        })
    }

    /** What goes out in other ways than by a request ends at a door behind which nobody is. */
    fun closeRest() {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) return
        val nowhere = ProxyConfig.Builder().addProxyRule("127.0.0.1:9").addBypassRule("127.0.0.1").build()
        ProxyController.getInstance().setProxyOverride(nowhere, Runnable::run) {}
    }
}
