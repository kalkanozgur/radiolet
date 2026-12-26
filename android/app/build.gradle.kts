plugins {
    id("com.android.application") version "9.5.3"
}

android {
    namespace = "io.github.kalkanozgur.radiolet"
    compileSdk = 37
    buildToolsVersion = "37.0.0"

    defaultConfig {
        applicationId = "io.github.kalkanozgur.radiolet"
        minSdk = 23
        targetSdk = 37
        versionCode = 3
        versionName = "0.2.1"
    }

    // The same key every time, or an installed app cannot be updated. It lives outside the repository;
    // without it the release build stays unsigned.
    val keystore = System.getenv("RADIOLET_KEYSTORE")
    if (!keystore.isNullOrEmpty()) {
        signingConfigs.create("release") {
            storeFile = file(keystore)
            storePassword = System.getenv("RADIOLET_KEY_PASSWORD")
            keyAlias = "radiolet"
            keyPassword = storePassword
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // The language can be chosen in the app, so every one has to be there.
    bundle {
        language {
            enableSplit = false
        }
    }

    lint {
        warningsAsErrors = true
        // Newer versions appear without any change here; they must not break CI.
        disable += listOf("GradleDependency", "AndroidGradlePluginVersion", "NewerVersionAvailable")
        // The only bitmap is the TV banner, which is always xhdpi.
        disable += "IconMissingDensityFolder"
    }
}

kotlin {
    compilerOptions {
        allWarningsAsErrors = true
    }
}

dependencies {
    val media3 = "1.11.2"
    implementation("androidx.media3:media3-exoplayer:$media3")
    implementation("androidx.media3:media3-exoplayer-hls:$media3")
    implementation("androidx.media3:media3-session:$media3")
    testImplementation("junit:junit:4.13.2")
}
