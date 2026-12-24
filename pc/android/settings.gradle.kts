// NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
// The Android app: its screens in Kotlin (Jetpack Compose), the Rust program under them (pc/src, the
// netherflow_android library). Built offline (build.sh): the Android Gradle plugin and Kotlin from ~/.gradle.
pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
    plugins {
        id("com.android.application") version "9.5.3"
        // (and the Kotlin it brings: 2.4.21, the one in ~/.gradle)
        id("org.jetbrains.kotlin.plugin.compose") version "2.4.21"
    }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "NetherFlow"
include(":app")
