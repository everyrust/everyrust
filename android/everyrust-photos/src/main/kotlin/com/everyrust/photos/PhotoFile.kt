package com.everyrust.photos

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.media.ExifInterface
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import android.util.Base64
import android.webkit.MimeTypeMap
import java.io.File
import java.io.InputStream
import java.util.UUID
import kotlin.math.max
import kotlin.math.roundToInt

private var isClean = false

/** Where the copies are, without those of the last time. */
@Synchronized
private fun folder(context: Context): File {
    val folder = File(context.cacheDir, "everyrust_photos")
    if (!isClean) folder.deleteRecursively()
    isClean = true
    folder.mkdirs()
    return folder
}

/** Where the camera or a copy can write a photo. */
internal fun newFile(context: Context) = File(folder(context), "${UUID.randomUUID()}.jpg")

/** Makes an upright and smaller copy, without the place and what else the camera wrote. */
internal fun copyPhoto(context: Context, photo: Uri, side: Int): Photo {
    val image =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) decode(context, photo, side)
        else decodeOld(context, photo, side)
    // A JPEG file has nothing that you can see through.
    val opaque = Bitmap.createBitmap(image.width, image.height, Bitmap.Config.ARGB_8888)
    Canvas(opaque).apply {
        drawColor(Color.WHITE)
        drawBitmap(image, 0f, 0f, null)
    }
    image.recycle()
    val file = newFile(context)
    file.outputStream().use { opaque.compress(Bitmap.CompressFormat.JPEG, 85, it) }
    val copy = Photo(Uri.fromFile(file).toString(), opaque.width, opaque.height)
    opaque.recycle()
    return copy
}

/** Copies the video as it is, because the picker lets the app read it only for a while. */
internal fun copyVideo(context: Context, video: Uri): VideoFile {
    val type = context.contentResolver.getType(video)
    val ending = MimeTypeMap.getSingleton().getExtensionFromMimeType(type) ?: "mp4"
    val file = File(folder(context), "${UUID.randomUUID()}.$ending")
    try {
        requireNotNull(context.contentResolver.openInputStream(video)) {
                "this video can't be read"
            }
            .use { input -> file.outputStream().use { input.copyTo(it) } }
        val retriever = MediaMetadataRetriever()
        try {
            retriever.setDataSource(file.path)
            fun number(key: Int) = retriever.extractMetadata(key)?.toLongOrNull() ?: 0L
            val width = number(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH).toInt()
            val height = number(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT).toInt()
            // A video that was taken upright is often stored on its side, with a turn.
            val isTurned = number(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION) % 180 == 90L
            return VideoFile(
                Uri.fromFile(file).toString(),
                if (isTurned) height else width,
                if (isTurned) width else height,
                number(MediaMetadataRetriever.METADATA_KEY_DURATION),
                file.length(),
            )
        } finally {
            retriever.release()
        }
    } catch (error: Exception) {
        file.delete()
        throw error
    }
}

/** Reads one of the copies, and no other file. */
internal fun readPhoto(context: Context, url: String): String {
    val name = File(requireNotNull(Uri.parse(url).path)).name
    return Base64.encodeToString(File(folder(context), name).readBytes(), Base64.NO_WRAP)
}

private fun scale(width: Int, height: Int, side: Int) =
    (side.toFloat() / max(width, height)).coerceAtMost(1f)

private fun decode(context: Context, photo: Uri, side: Int): Bitmap =
    ImageDecoder.decodeBitmap(ImageDecoder.createSource(context.contentResolver, photo)) {
        decoder,
        info,
        _ ->
        val scale = scale(info.size.width, info.size.height, side)
        decoder.setTargetSize(
            (info.size.width * scale).roundToInt().coerceAtLeast(1),
            (info.size.height * scale).roundToInt().coerceAtLeast(1),
        )
        // A picture in the memory of the screen can't be drawn into another one.
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
    }

/** For Android 8. */
private fun decodeOld(context: Context, photo: Uri, side: Int): Bitmap {
    fun <T> read(use: (InputStream) -> T): T =
        requireNotNull(context.contentResolver.openInputStream(photo)).use(use)

    val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    read { BitmapFactory.decodeStream(it, null, size) }
    // Less memory, but it can only halve the size again and again.
    var sample = 1
    while (max(size.outWidth, size.outHeight) / (sample * 2) >= side) sample *= 2
    val options = BitmapFactory.Options().apply { inSampleSize = sample }
    val large =
        requireNotNull(read { BitmapFactory.decodeStream(it, null, options) }) {
            "this photo can't be read"
        }
    val turn = Matrix()
    val scale = scale(large.width, large.height, side)
    turn.postScale(scale, scale)
    when (read { ExifInterface(it).getAttributeInt(ExifInterface.TAG_ORIENTATION, 1) }) {
        2 -> turn.postScale(-1f, 1f)
        3 -> turn.postRotate(180f)
        4 -> turn.postScale(1f, -1f)
        5 -> turn.apply { postRotate(90f); postScale(-1f, 1f) }
        6 -> turn.postRotate(90f)
        7 -> turn.apply { postRotate(-90f); postScale(-1f, 1f) }
        8 -> turn.postRotate(-90f)
    }
    return Bitmap.createBitmap(large, 0, 0, large.width, large.height, turn, true)
}
