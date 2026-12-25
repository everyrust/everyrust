package com.everyrust.files

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import android.webkit.MimeTypeMap
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments
import com.everyrust.ui.Plugin
import com.everyrust.ui.PluginRegistry
import com.everyrust.ui.askActivity
import java.io.File
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable

/**
 * The Android part of the crate `everyrust_files`:
 * `EveryrustApp(library = "...", plugins = listOf(FilesPlugin()))`.
 */
class FilesPlugin : Plugin {
    override fun register(registry: PluginRegistry) {
        registry.call("everyrust_files.pick") { context, wanted: PickFiles ->
            val types = wanted.types.ifEmpty { listOf("*/*") }.toTypedArray()
            val picked = context.askActivity(Pick(wanted.several), types)
            withContext(Dispatchers.IO) { picked.map { copy(context, it) } }
        }
        registry.call("everyrust_files.read") { context, file: ReadFile ->
            withContext(Dispatchers.IO) { read(context, file.url) }
        }
        registry.call("everyrust_files.save") { context, file: SaveFile ->
            val place = context.askActivity(CreateDocument(typeOf(file.name)), file.name)
            if (place != null) withContext(Dispatchers.IO) { write(context, file, place) }
            place != null
        }
    }
}

/** One or several files. Android has a contract for each of them. */
private class Pick(several: Boolean) : ActivityResultContract<Array<String>, List<Uri>>() {
    private val one = OpenDocument()
    private val several = if (several) OpenMultipleDocuments() else null

    override fun createIntent(context: Context, input: Array<String>): Intent =
        (several ?: one)
            .createIntent(context, input)
            // Not a document that is only on a website, such as one of Google Docs.
            .addCategory(Intent.CATEGORY_OPENABLE)

    override fun parseResult(resultCode: Int, intent: Intent?): List<Uri> =
        several?.parseResult(resultCode, intent)
            ?: listOfNotNull(one.parseResult(resultCode, intent))
}

private var isClean = false

/** Where the copies are, without those of the last time. */
@Synchronized
private fun folder(context: Context): File {
    val folder = File(context.cacheDir, "everyrust_files")
    if (!isClean) folder.deleteRecursively()
    isClean = true
    folder.mkdirs()
    return folder
}

private fun copy(context: Context, file: Uri): PickedFile {
    val copy = File(folder(context), UUID.randomUUID().toString())
    requireNotNull(context.contentResolver.openInputStream(file)) { "this file can't be read" }
        .use { from -> copy.outputStream().use { from.copyTo(it) } }
    return PickedFile(
        url = Uri.fromFile(copy).toString(),
        name = nameOf(context, file),
        size = copy.length(),
        type = context.contentResolver.getType(file),
    )
}

private fun nameOf(context: Context, file: Uri): String {
    val columns = arrayOf(OpenableColumns.DISPLAY_NAME)
    val name =
        context.contentResolver.query(file, columns, null, null, null)?.use {
            if (it.moveToFirst()) it.getString(0) else null
        }
    return name ?: file.lastPathSegment ?: "file"
}

/** Reads one of the copies, and no other file. */
private fun read(context: Context, url: String): String {
    val name = File(requireNotNull(Uri.parse(url).path)).name
    return Base64.encodeToString(File(folder(context), name).readBytes(), Base64.NO_WRAP)
}

private fun write(context: Context, file: SaveFile, place: Uri) {
    val bytes = Base64.decode(file.bytes, Base64.DEFAULT)
    // Without the "t", the end of a longer file that was there stays.
    val output = context.contentResolver.openOutputStream(place, "wt")
    requireNotNull(output) { "this file can't be written" }.use { it.write(bytes) }
}

private fun typeOf(name: String): String {
    val end = name.substringAfterLast('.', "").lowercase()
    return MimeTypeMap.getSingleton().getMimeTypeFromExtension(end) ?: "application/octet-stream"
}

// The same fields as in Rust.

@Serializable private class PickFiles(val several: Boolean, val types: List<String>)

@Serializable private class ReadFile(val url: String)

@Serializable private class SaveFile(val name: String, val bytes: String)

@Serializable
private class PickedFile(val url: String, val name: String, val size: Long, val type: String?)
