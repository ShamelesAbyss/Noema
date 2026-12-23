plugins {
    id("com.android.application") version "8.7.3"
}

val noemaAbi = providers.gradleProperty("noemaAbi").orElse("arm64-v8a").get()
require(noemaAbi in setOf("arm64-v8a", "x86_64")) { "Unsupported NOEMA test ABI" }
val noemaRevision = providers.gradleProperty("noemaRevision").orElse("local").get()
require(noemaRevision.matches(Regex("[a-z0-9]{4,12}"))) { "Invalid test revision" }

android {
    namespace = "com.shamelesabyss.noema.android"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.shamelesabyss.noema.android.wild.adaptive"
        minSdk = 26
        targetSdk = 35
        versionCode = 25000
        versionName = "0.25.0-wilds-adaptive.$noemaRevision"
        ndk { abiFilters += noemaAbi }
    }

    // A distributable test-key build, with Android debugging disabled.
    // This does not promise a persistent Play/release signing identity.
    buildTypes.named("release") {
        isDebuggable = false
        signingConfig = signingConfigs.getByName("debug")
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
