package app.prometheus.phone

import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/** As long as the longest one the PC makes: with a meeting point and two addresses. */
private const val WORDS = "https://github.com/Lino-Roumat/prometheus/releases/latest/download/Prometheus.apk" +
    "#1~MuOA2ZR6fRDjp2am7mVpGQ~xAFKze2eNlTzVFRrJsTm3LGjyNXl9owQXM7P-R31NeQ~euc1-1.relay.n0.iroh.link~192.168.178.123:54321,100.100.100.100:54321"

class CodesTest {
    private val width = 1280
    private val height = 720
    private val row = 1344

    /** A camera's view of a monitor with the code on it, `side` points large and turned by `degrees`. */
    private fun view(side: Int, degrees: Double): ByteArray {
        val code = QRCodeWriter().encode(WORDS, BarcodeFormat.QR_CODE, 0, 0, mapOf(EncodeHintType.MARGIN to 4))
        val chance = Random(1)
        val (c, s) = cos(Math.toRadians(degrees)) to sin(Math.toRadians(degrees))
        return ByteArray(row * height) { at ->
            val (x, y) = (at % row - width / 2) to (at / row - height / 2)
            val u = ((x * c + y * s) / side + .5) * code.width
            val v = ((y * c - x * s) / side + .5) * code.height
            val inside = u >= 0 && v >= 0 && u < code.width && v < code.height
            val point = if (!inside) 120 else if (code[u.toInt(), v.toInt()]) 45 else 225
            (point + chance.nextInt(-24, 25)).coerceIn(0, 255).toByte()
        }
    }

    @Test
    fun `finds the code near and far, straight and turned`() {
        val codes = Codes()
        for ((side, degrees) in listOf(650 to 0.0, 480 to 12.0, 420 to 90.0, 330 to -30.0, 260 to 180.0)) {
            assertEquals("$side points, $degrees degrees", WORDS, codes.find(view(side, degrees), row, width, height))
        }
    }

    @Test
    fun `sees nothing where there is nothing`() {
        assertNull(Codes().find(ByteArray(row * height) { Random(it).nextInt().toByte() }, row, width, height))
    }
}
