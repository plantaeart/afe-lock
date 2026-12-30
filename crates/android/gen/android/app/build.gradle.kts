import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

// The release key is the publisher's own and never in the repository.
val keyFile = file("${System.getProperty("user.home")}/.config/afe-lock/keystore.properties")
val releaseKey = Properties().apply {
    if (keyFile.exists()) {
        keyFile.inputStream().use { load(it) }
    }
}

// The one version of the project, in the workspace's Cargo.toml.
val appVersion = Regex("(?m)^version = \"(\\d+)\\.(\\d+)\\.(\\d+)\"")
    .find(rootProject.file("../../../../Cargo.toml").readText())!!
val (major, minor, patch) = appVersion.destructured

android {
    compileSdk = 37
    namespace = "io.github.plantaeart.afelock"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        applicationId = "io.github.plantaeart.afelock"
        minSdk = 24
        targetSdk = 37
        versionCode = major.toInt() * 1_000_000 + minor.toInt() * 1_000 + patch.toInt()
        versionName = "$major.$minor.$patch"
    }
    signingConfigs {
        if (keyFile.exists()) {
            create("release") {
                storeFile = keyFile.resolveSibling(releaseKey.getProperty("storeFile"))
                storePassword = releaseKey.getProperty("password")
                keyAlias = releaseKey.getProperty("alias")
                keyPassword = releaseKey.getProperty("password")
            }
        }
    }
    buildTypes {
        getByName("debug") {
            // A package of its own: a try on a phone never touches the app in use there.
            // Written by Tauri from tauri.conf.json.
            applicationIdSuffix = ".test"
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            // Without the publisher's key, a release is signed with this computer's debug key.
            signingConfig = signingConfigs.getByName(if (keyFile.exists()) "release" else "debug")
            // Kept whole: the core calls the Kotlin by name, and the speed is in the Rust.
            optimization {
               enable = false
            }
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.4")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.0")
}

apply(from = file("tauri.build.gradle.kts"))
