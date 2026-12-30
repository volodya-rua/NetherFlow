// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "io.github.volodya_rua.netherflow"
    compileSdk { version = release(37) { minorApiLevel = 2 } } // (Compose 1.13 asks for it)
    defaultConfig {
        // (an id of its own while it's built, beside the current phone app)
        applicationId = "io.github.volodya_rua.netherflow.native"
        minSdk = 26 // (Android 8.0: AAudio, which the sound engine plays through)
        targetSdk = 36
        versionCode = 26 // (1.6.11 was 25)
        versionName = "1.6.12"
        // (only the kinds of phone the Rust library is there for: a library of Compose's own is there for all, and a phone
        // that found its kind by that one had no app)
        ndk { abiFilters += (findProperty("abi") as String?)?.split(",")?.toSet() ?: file("src/main/jniLibs").list().orEmpty().toSet() } // (-Pabi=x86_64: one kind alone, a test's)
    }
    buildFeatures { compose = true }
    buildTypes {
        // (what phones get: R8's own smaller, quicker code; signed again by ready.sh — the release key only when
        // NETHERFLOW_SIGNING names its folder, else the debug key)
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "keep.pro")
            signingConfig = signingConfigs.getByName("debug")
        }
        // (the release app itself, beside the real one, timing itself: src/bench — never handed out)
        create("bench") {
            initWith(getByName("release"))
            applicationIdSuffix = ".bench"
            matchingFallbacks += "release"
        }
    }
    lint { checkReleaseBuilds = false }
    // (the library keeps its fonts and pictures packed: stored as they are, read in place — never unpacked at install)
    packaging { jniLibs { useLegacyPackaging = false } }
}

dependencies {
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.compose.foundation:foundation:1.13.0")
    implementation("androidx.compose.animation:animation:1.13.0")
    implementation("androidx.compose.ui:ui:1.13.0")
}
