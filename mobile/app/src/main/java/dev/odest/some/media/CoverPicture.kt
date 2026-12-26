package dev.odest.some.media

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.ExifInterface
import android.net.Uri
import android.util.Log
import coil3.SingletonImageLoader
import coil3.request.ErrorResult
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.size.Precision
import coil3.toBitmap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream

/** The largest file that is read, in bytes. No picture is that large. */
private const val LARGEST_FILE = 64 * 1024 * 1024

/** The most a cover adds to a song, in bytes. */
private const val LARGEST_COVER = 4 * 1024 * 1024

/** How large it is where it has to be written anew, in pixels. */
private const val COVER_SIDE = 1500
private const val COVER_QUALITY = 90

/**
 * The picture at [uri] as a song can have it, or null if it can't be read. It stays as it is if
 * players know its kind, it is the right way up, and no larger than a cover has to be.
 */
internal suspend fun coverFrom(context: Context, uri: Uri): ByteArray? = withContext(Dispatchers.IO) {
    try {
        val file = context.contentResolver.openInputStream(uri)?.use { it.readUpTo(LARGEST_FILE) } ?: return@withContext null
        val request = ImageRequest.Builder(context).data(file).size(COVER_SIDE).precision(Precision.INEXACT).allowHardware(false).build()
        when (val result = SingletonImageLoader.get(context).execute(request)) {
            is SuccessResult -> if (file.isCover()) file else ByteArrayOutputStream().use { out ->
                result.image.toBitmap().compress(Bitmap.CompressFormat.JPEG, COVER_QUALITY, out)
                out.toByteArray()
            }
            is ErrorResult -> throw result.throwable
        }
    } catch (e: Exception) {
        // Whatever the app that has it, or what reads pictures, threw
        Log.w("CoverPicture", "A picture can't be read", e)
        null
    }
}

/** The type of the picture in it, or null if it has none. */
internal fun ByteArray.pictureType(): String? {
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(this, 0, size, options)
    return options.outMimeType
}

private fun ByteArray.isCover(): Boolean {
    val type = pictureType()
    if (type != "image/jpeg" && type != "image/png" || size > LARGEST_COVER) return false
    val turn = ExifInterface(ByteArrayInputStream(this)).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
    // Not every player turns it.
    return turn == ExifInterface.ORIENTATION_NORMAL || turn == ExifInterface.ORIENTATION_UNDEFINED
}

/** All of it, or null if that is more than [most] bytes. */
private fun InputStream.readUpTo(most: Int): ByteArray? {
    val out = ByteArrayOutputStream()
    val buffer = ByteArray(64 * 1024)
    while (true) {
        val count = read(buffer)
        if (count < 0) return out.toByteArray()
        if (out.size() + count > most) return null
        out.write(buffer, 0, count)
    }
}
