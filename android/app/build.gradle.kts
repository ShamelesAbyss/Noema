plugins {
    id("com.android.application") version "8.7.3"
}

android {
    namespace = "com.shamelesabyss.noema.android"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.shamelesabyss.noema.android"
        minSdk = 26
        targetSdk = 35
        versionCode = 240
        versionName = "0.24.0-android-alpha"
        ndk { abiFilters += "arm64-v8a" }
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
