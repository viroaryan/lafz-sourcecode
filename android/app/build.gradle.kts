import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "app.lafz"
    compileSdk = 37
    compileSdkMinor = 2
    defaultConfig {
        applicationId = "app.lafz"
        minSdk = 26
        targetSdk = 36
        versionCode = 3
        versionName = "0.2.1"
    }
    // the store's upload key: android/upload.properties (never in git) with file, alias and password
    val upload = rootProject.file("upload.properties").takeIf { it.exists() }?.let { f -> Properties().apply { f.inputStream().use(::load) } }
    if (upload != null) signingConfigs.create("upload") {
        storeFile = file(upload.getProperty("file")); keyAlias = upload.getProperty("alias")
        storePassword = upload.getProperty("password"); keyPassword = upload.getProperty("password")
    }
    buildFeatures { compose = true }
    androidResources { noCompress += listOf("onnx", "bin", "tpar", "tzf", "spm") }
    buildTypes {
        debug { ndk { abiFilters += listOf("arm64-v8a", "x86_64") } }
        release {
            // the engine is built for these phones only, so the app must not install on others
            ndk { abiFilters += "arm64-v8a" }
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // without the upload key: good for installing by hand only
            signingConfig = signingConfigs.getByName(if (upload != null) "upload" else "debug")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.animation:animation")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.customview:customview:1.2.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
}
