package app.prometheus.phone

import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.ReaderException
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader

/** Finds the words of a code in what the camera sees: how bright each point is, row after row. */
class Codes {
    private val reader = QRCodeReader()

    fun find(bright: ByteArray, row: Int, width: Int, height: Int): String? = try {
        val seen = PlanarYUVLuminanceSource(bright, row, height, 0, 0, width, height, false)
        reader.decode(BinaryBitmap(HybridBinarizer(seen)), mapOf(DecodeHintType.TRY_HARDER to true)).text
    } catch (_: ReaderException) {
        null
    } finally {
        reader.reset()
    }
}
