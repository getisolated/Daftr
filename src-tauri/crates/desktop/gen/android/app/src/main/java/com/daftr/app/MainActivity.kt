package com.daftr.app

import android.net.wifi.WifiManager
import android.os.Bundle
import android.view.View
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.annotation.Keep
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import kotlin.math.roundToInt

class MainActivity : TauriActivity() {
  // Sans ce verrou, Android filtre les paquets multicast et mDNS ne reçoit rien
  private var multicastLock: WifiManager.MulticastLock? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // La page s'arrête aux barres système et au clavier : rien d'interactif dessous
    ViewCompat.setOnApplyWindowInsetsListener(findViewById<View>(android.R.id.content)) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or
          WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime()
      )
      view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  // Appelée depuis Rust (`main_window::apply_text_size`). Remplacer `textZoom` efface la taille choisie dans Android :
  // elle est donc reprise ici
  @Keep
  fun setTextSize(webView: WebView, percent: Int) {
    webView.settings.textZoom = (percent * resources.configuration.fontScale).roundToInt()
  }

  override fun onStart() {
    super.onStart()
    val wifi = applicationContext.getSystemService(WIFI_SERVICE) as WifiManager
    multicastLock = wifi.createMulticastLock("daftr-mdns").apply {
      setReferenceCounted(false)
      acquire()
    }
  }

  override fun onStop() {
    multicastLock?.release()
    multicastLock = null
    super.onStop()
  }
}
