// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
package io.github.volodya_rua.netherflow

import android.app.Activity
import android.app.PendingIntent
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.provider.Settings
import java.io.File

// Settings › Update's APK (downloaded and checked by the app: update.rs) given to Android's own installer — as the
// current app's UpdatePlugin.apk: Android asks once whether NetherFlow may install apps, then asks the user about this
// one, and only takes it if it's signed with the same key. What comes of it goes back to the app ("installer").
object Install {
    const val DONE = "io.github.volodya_rua.netherflow.INSTALLED"
    private val key = java.util.UUID.randomUUID().toString() // (this run's: any app can open MainActivity, the installer alone answers with it)

    fun apk(a: Activity, path: String) {
        if (Build.VERSION.SDK_INT >= 26 && !a.packageManager.canRequestPackageInstalls()) {
            // (a TV may have no such page: its security settings then, or its settings)
            val open = listOf(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + a.packageName)), Intent(Settings.ACTION_SECURITY_SETTINGS), Intent(Settings.ACTION_SETTINGS))
                .any { try { a.startActivity(it); true } catch (e: Exception) { false } }
            Core.nativeSend("installer", if (open) "allow" else "failed this device has no page to allow it")
            return
        }
        Thread {
            try {
                val f = File(path)
                val pi = a.packageManager.packageInstaller
                val id = pi.createSession(PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL))
                pi.openSession(id).use { s ->
                    f.inputStream().use { i -> s.openWrite("NetherFlow.apk", 0, f.length()).use { o -> i.copyTo(o); s.fsync(o) } }
                    val back = Intent(a, MainActivity::class.java).setAction(DONE).putExtra("key", key)
                    val flags = PendingIntent.FLAG_UPDATE_CURRENT or (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
                    s.commit(PendingIntent.getActivity(a, 7, back, flags).intentSender)
                }
            } catch (e: Exception) {
                Core.nativeSend("installer", "failed ${e.message}")
            }
        }.start()
    }

    // (the installer's answer, to MainActivity: its own box shown when it asks the user — else done, or why not)
    fun answer(a: Activity, i: Intent): Boolean {
        if (i.action != DONE) return false
        if (i.getStringExtra("key") != key) return true
        when (val st = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                @Suppress("DEPRECATION") val ask = i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
                if (ask != null) a.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                Core.nativeSend("installer", "asked")
            }
            PackageInstaller.STATUS_SUCCESS -> Core.nativeSend("installer", "done")
            else -> Core.nativeSend("installer", "failed ${i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: st}")
        }
        return true
    }
}
