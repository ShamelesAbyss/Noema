plugins {
    id("com.android.application") version "8.7.3"
}

val noemaAbi = providers.gradleProperty("noemaAbi").orElse("arm64-v8a").get()
require(noemaAbi in setOf("arm64-v8a", "x86_64")) { "Unsupported NOEMA test ABI" }

android {
    namespace = "com.shamelesabyss.noema.android"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.shamelesabyss.noema.android"
        minSdk = 26
        targetSdk = 35
        versionCode = 240
        versionName = "0.24.0-android-alpha"
        ndk { abiFilters += noemaAbi }
    }

    sourceSets.named("main") {
        java.srcDir(layout.buildDirectory.dir("generated/noema-java"))
        jniLibs.srcDir(layout.buildDirectory.dir("generated/noema-jni"))
        assets.srcDir(layout.buildDirectory.dir("generated/noema-assets"))
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
