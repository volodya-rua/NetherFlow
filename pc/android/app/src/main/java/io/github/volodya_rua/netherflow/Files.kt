// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.Manifest
import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import java.io.File

// Files in and out: Android's own box for choosing some (songs, pictures, fonts…), a picture or video the app made put
// in the phone's Pictures, and a picture copied.
object Files {
    const val PICK = 42
    const val SAVE = 43
    private var kinds = listOf<String>()
    private var toSave: String? = null

    private fun mime(ext: String) = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext)

    // Android's file box ("*.png;*.jpg": what may be picked); the ones picked go back as "picked", none as an empty one.
    fun pick(a: Activity, spec: String) {
        kinds = spec.split(";").map { it.substringAfterLast('.').lowercase() }
        val m = kinds.map { mime(it) }
        val i = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        if (m.none { it == null }) i.putExtra(Intent.EXTRA_MIME_TYPES, m.filterNotNull().distinct().toTypedArray()) // (one Android has no kind for: everything shown)
        try {
            a.startActivityForResult(i, PICK)
        } catch (_: Exception) {
            Core.nativeSend("picked", "")
        }
    }

    // (copied into the app's own files, under their own names: what's picked is only lent, and Rust reads paths)
    // ponytail: a copy stays when what it's for keeps its own; sweep by what's still named in the store if the space matters
    fun picked(a: Activity, data: Intent?) {
        val uris = data?.clipData?.let { c -> (0 until c.itemCount).map { c.getItemAt(it).uri } } ?: listOfNotNull(data?.data)
        Thread {
            val dir = File(a.filesDir, "picked/${System.currentTimeMillis()}")
            val got = uris.mapNotNull { u ->
                runCatching {
                    val name = a.contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "file"
                    val f = File(name.replace('/', '_').replace('\n', ' '))
                    if (f.extension.lowercase() !in kinds) return@runCatching null
                    dir.mkdirs()
                    val to = generateSequence(0) { it + 1 }.map { File(dir, if (it == 0) f.name else "${f.nameWithoutExtension} ($it).${f.extension}") }.first { !it.exists() }
                    runCatching { a.contentResolver.openInputStream(u)!!.use { from -> to.outputStream().use { from.copyTo(it) } } }.onFailure { to.delete() }.getOrThrow() // (none half copied stays)
                    to.path
                }.getOrNull()
            }
            dir.delete() // (none in it: gone too)
            Core.nativeSend("picked", got.joinToString("\n"))
        }.start()
    }

    // A picture or video the app has made and written, into the phone's own Pictures (its gallery shows it there); the
    // app's own copy then goes.
    fun gallery(a: Activity, path: String) {
        if (Build.VERSION.SDK_INT < 29 && a.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED) {
            toSave = path
            return a.requestPermissions(arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), SAVE)
        }
        Thread {
            val f = File(path)
            val r = runCatching {
                val type = mime(f.extension.lowercase()) ?: "image/jpeg"
                if (Build.VERSION.SDK_INT >= 29) {
                    val all = if (type.startsWith("video")) MediaStore.Video.Media.EXTERNAL_CONTENT_URI else MediaStore.Images.Media.EXTERNAL_CONTENT_URI
                    val v = ContentValues().apply {
                        put(MediaStore.MediaColumns.DISPLAY_NAME, f.name)
                        put(MediaStore.MediaColumns.MIME_TYPE, type)
                        put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_PICTURES + "/NetherFlow")
                        put(MediaStore.MediaColumns.IS_PENDING, 1)
                    }
                    val u = a.contentResolver.insert(all, v)!!
                    try {
                        a.contentResolver.openOutputStream(u)!!.use { to -> f.inputStream().use { it.copyTo(to) } }
                        a.contentResolver.update(u, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
                    } catch (e: Exception) {
                        a.contentResolver.delete(u, null, null)
                        throw e
                    }
                } else {
                    val dir = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_PICTURES), "NetherFlow").apply { mkdirs() }
                    val to = generateSequence(0) { it + 1 }.map { File(dir, if (it == 0) f.name else "${f.nameWithoutExtension} ($it).${f.extension}") }.first { !it.exists() }
                    f.copyTo(to)
                    MediaScannerConnection.scanFile(a, arrayOf(to.path), arrayOf(type), null)
                }
                if (path.startsWith(a.filesDir.path)) f.delete()
            }
            Core.nativeSend("gallery", r.exceptionOrNull()?.let { "failed ${it.message}" } ?: "saved")
        }.start()
    }

    fun allowed(a: Activity, yes: Boolean) {
        val p = toSave ?: return
        toSave = null
        if (yes) gallery(a, p) else Core.nativeSend("gallery", "failed Android didn't allow it")
    }

    // (the picture in the app's cache — copied.png —, lent to whoever pastes it)
    fun copyPicture(a: Activity) {
        val u = Uri.parse("content://${a.packageName}.copied/${System.currentTimeMillis()}.png")
        (a.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newUri(a.contentResolver, "NetherFlow", u))
    }
}

// The one picture copied last, read by the app it's pasted in (Android lends it that address with the paste).
class Copied : ContentProvider() {
    override fun onCreate() = true
    override fun getType(u: Uri) = "image/png"
    override fun openFile(u: Uri, mode: String): ParcelFileDescriptor = ParcelFileDescriptor.open(File(context!!.cacheDir, "copied.png"), ParcelFileDescriptor.MODE_READ_ONLY)
    override fun query(u: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?) = null
    override fun insert(u: Uri, v: ContentValues?) = null
    override fun delete(u: Uri, s: String?, a: Array<out String>?) = 0
    override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<out String>?) = 0
}
