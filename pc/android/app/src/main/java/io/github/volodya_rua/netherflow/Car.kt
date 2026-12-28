// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.content.Context
import android.content.pm.PackageManager
import android.media.MediaDescription
import android.media.browse.MediaBrowser.MediaItem
import android.os.Build
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest

// The library as a car's screen shows it (Android Auto; the phone's own media controls too): liked songs, recently
// played and the playlists, each song [id, title, artist] — a light copy the app sends when it changes (android.rs,
// car), kept in a file so it's there when a car connects with the app closed. PlaybackService gives it.
object Car {
    const val ROOT = "root"
    private const val SHELF = "car-library.json"
    @Volatile private var lib: JSONObject? = null

    fun keep(c: Context, json: String) {
        lib = JSONObject(json)
        runCatching { File(c.filesDir, SHELF).writeText(json) }
    }

    private fun library(c: Context) = lib ?: runCatching { JSONObject(File(c.filesDir, SHELF).readText()) }.getOrDefault(JSONObject()).also { lib = it }

    // (every list a car may have open: told to look again when the library changes)
    fun lists(c: Context) = listOf(ROOT, "liked", "recent", "playlists") + all(library(c).optJSONArray("playlists")).map { "pl:" + (it as JSONObject).optString("id") }

    private fun all(a: JSONArray?) = if (a == null) emptyList() else (0 until a.length()).map { a.get(it) }

    private fun folder(id: String, title: String, sub: String) =
        MediaItem(MediaDescription.Builder().setMediaId(id).setTitle(title).setSubtitle(sub).build(), MediaItem.FLAG_BROWSABLE)

    fun children(c: Context, parent: String): MutableList<MediaItem> {
        val l = library(c)
        val pls = all(l.optJSONArray("playlists")).map { it as JSONObject }
        val n = { a: JSONArray? -> (a?.length() ?: 0).let { "$it song${if (it == 1) "" else "s"}" } }
        return when (parent) {
            ROOT -> mutableListOf(
                folder("liked", "Liked songs", n(l.optJSONArray("liked"))),
                folder("recent", "Recently played", n(l.optJSONArray("recent"))),
                folder("playlists", "Playlists", "${pls.size} playlist${if (pls.size == 1) "" else "s"}"))
            "playlists" -> pls.map { folder("pl:" + it.optString("id"), it.optString("name"), n(it.optJSONArray("tracks"))) }.toMutableList()
            else -> {
                val songs = if (parent == "liked" || parent == "recent") l.optJSONArray(parent) else pls.find { "pl:" + it.optString("id") == parent }?.optJSONArray("tracks")
                all(songs).mapIndexed { i, t ->
                    t as JSONArray
                    // (its id: which list, where in it and which song — the app plays it in that list)
                    val id = JSONArray().put(parent).put(i).put(t.optString(0)).toString()
                    MediaItem(MediaDescription.Builder().setMediaId(id).setTitle(t.optString(1)).setSubtitle(t.optString(2)).build(), MediaItem.FLAG_PLAYABLE)
                }.toMutableList()
            }
        }
    }

    // Who's shown the library: NetherFlow itself; the system's own media controls (signed as the system is, or holding
    // the permission only system apps get); Android Auto and Google's assistant by their signing certificates — an app
    // can take a package's name where that package isn't installed, never its signature. Any other app gets the
    // controls, not the list of what you listen to.
    private val SIGNED = mapOf(
        "com.google.android.projection.gearhead" to listOf("1ca8dcc0bed3cbd872d2cb791200c0292ca9975768a82d676b8b424fb65b5295", "fdb00c43dbde8b51cb312aa81d3b5fa17713adb94b28f598d77f8eb89daceedf"),
        "com.google.android.googlequicksearchbox" to listOf("f0fd6c5b410f25cb25c3b53346c8972fae30f8ee7411df910480ad6b2d60db83"),
    )

    fun trusted(c: Context, client: String, uid: Int): Boolean {
        if (uid == android.os.Process.myUid() || uid == android.os.Process.SYSTEM_UID) return true
        val pm = c.packageManager
        if (pm.getPackagesForUid(uid)?.contains(client) != true) return false // (the name it gave is its own)
        if (pm.checkSignatures("android", client) == PackageManager.SIGNATURE_MATCH) return true
        if (pm.checkPermission("android.permission.MEDIA_CONTENT_CONTROL", client) == PackageManager.PERMISSION_GRANTED) return true
        val want = SIGNED[client] ?: return false
        return certs(pm, client).any { it in want }
    }

    // (a package's signing certificates — with a rotated key, the ones before too —, as SHA-256 hex)
    @Suppress("DEPRECATION")
    private fun certs(pm: PackageManager, pkg: String): List<String> = runCatching {
        val sigs = if (Build.VERSION.SDK_INT >= 28) {
            val s = pm.getPackageInfo(pkg, PackageManager.GET_SIGNING_CERTIFICATES).signingInfo
            if (s == null) emptyArray() else if (s.hasMultipleSigners()) s.apkContentsSigners else s.signingCertificateHistory
        } else pm.getPackageInfo(pkg, PackageManager.GET_SIGNATURES).signatures ?: emptyArray()
        sigs.map { s -> MessageDigest.getInstance("SHA-256").digest(s.toByteArray()).joinToString("") { "%02x".format(it) } }
    }.getOrDefault(emptyList())
}
