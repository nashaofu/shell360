package com.nashaofu.shell360.bridge

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.webkit.MimeTypeMap
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import java.util.concurrent.CompletableFuture
import java.util.concurrent.atomic.AtomicReference
import org.json.JSONArray

class AndroidFileBridge(private val activity: ComponentActivity) {
    private val pendingOpen = AtomicReference<CompletableFuture<Any?>?>()
    private val pendingSave = AtomicReference<CompletableFuture<String?>?>()

    private val openDocument = activity.registerForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri ->
        pendingOpen.getAndSet(null)?.complete(uri?.also(::persistReadPermission)?.toString())
    }
    private val openDocuments = activity.registerForActivityResult(
        ActivityResultContracts.OpenMultipleDocuments(),
    ) { uris ->
        val paths = uris.map { it.also(::persistReadPermission).toString() }
        pendingOpen.getAndSet(null)?.complete(if (paths.isEmpty()) null else JSONArray(paths))
    }

    private val createDocument = activity.registerForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val uri = result.data?.data?.takeIf { result.resultCode == Activity.RESULT_OK }
        pendingSave.getAndSet(null)?.complete(uri?.also(::persistWritePermission)?.toString())
    }

    fun open(multiple: Boolean): Any? {
        val future = CompletableFuture<Any?>()
        if (!pendingOpen.compareAndSet(null, future)) {
            throw NativeBridgeException("BRIDGE_BUSY", "A file picker is already open.")
        }
        activity.runOnUiThread {
            try {
                if (multiple) {
                    openDocuments.launch(arrayOf("*/*"))
                } else {
                    openDocument.launch(arrayOf("*/*"))
                }
            } catch (error: Exception) {
                pendingOpen.getAndSet(null)?.completeExceptionally(error)
            }
        }
        return future.get()
    }

    fun save(filename: String): String? {
        val future = CompletableFuture<String?>()
        if (!pendingSave.compareAndSet(null, future)) {
            throw NativeBridgeException("BRIDGE_BUSY", "A file picker is already open.")
        }
        activity.runOnUiThread {
            try {
                val extension = filename.substringAfterLast('.', "").lowercase()
                val mimeType = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension)
                    ?: "application/octet-stream"
                val intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType(mimeType)
                    .putExtra(Intent.EXTRA_TITLE, filename)
                createDocument.launch(intent)
            } catch (error: Exception) {
                pendingSave.getAndSet(null)?.completeExceptionally(error)
            }
        }
        return future.get()
    }

    fun dispose() {
        val error = NativeBridgeException("BRIDGE_DISPOSED", "The file picker was closed.")
        pendingOpen.getAndSet(null)?.completeExceptionally(error)
        pendingSave.getAndSet(null)?.completeExceptionally(error)
    }

    private fun persistReadPermission(uri: Uri) {
        runCatching {
            activity.contentResolver.takePersistableUriPermission(
                uri,
                android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION,
            )
        }
    }

    private fun persistWritePermission(uri: Uri) {
        runCatching {
            activity.contentResolver.takePersistableUriPermission(
                uri,
                android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or
                    android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
            )
        }
    }
}
