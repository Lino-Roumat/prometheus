import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
}

/** The app has the version of the PC it was made with. */
val made = Regex("\"version\": \"(\\d+)\\.(\\d+)\\.(\\d+)\"").find(file("../../package.json").readText())!!.destructured
val (major, minor, patch) = made

android {
    namespace = "app.prometheus.phone"
    compileSdk = 36
    // the same one builds the Rust part, see scripts/app-line.mjs
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "app.prometheus.phone"
        minSdk = 29
        targetSdk = 36
        versionCode = major.toInt() * 10000 + minor.toInt() * 100 + patch.toInt()
        versionName = "$major.$minor.$patch"
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }

    // Android only installs an update that is signed with the same key as before. The real one is a secret of the
    // repository, see "The phone app" in ARCHITECTURE.md. Without it the app can be tried, but not published.
    val key = System.getenv("ANDROID_KEY_FILE")
    signingConfigs {
        if (key != null) create("published") {
            storeFile = file(key)
            // the file itself is the secret, this only opens it
            storePassword = "prometheus"
            keyAlias = "prometheus"
            keyPassword = "prometheus"
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "keep.pro")
            signingConfig = signingConfigs.getByName(if (key != null) "published" else "debug")
        }
    }
    buildFeatures { buildConfig = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    lint {
        warningsAsErrors = true
        // newer ones come with a version of Prometheus, not whenever they appear
        disable += listOf("GradleDependency", "AndroidGradlePluginVersion", "NewerVersionAvailable", "OldTargetApi")
        // some libraries bring checks that were made for an older lint
        disable += "ObsoleteLintCustomCheck"
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_17
        allWarningsAsErrors = true
    }
}

dependencies {
    implementation("androidx.activity:activity-ktx:1.13.1")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("androidx.webkit:webkit:1.18.0")
    val camera = "1.6.2"
    implementation("androidx.camera:camera-camera2:$camera")
    implementation("androidx.camera:camera-lifecycle:$camera")
    implementation("androidx.camera:camera-view:$camera")
    implementation("com.google.zxing:core:3.5.4")
    testImplementation("junit:junit:4.13.2")
}
