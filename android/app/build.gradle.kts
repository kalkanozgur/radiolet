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
        // `-Ptv` makes the television's release: the same app under its own version, updated from its own releases (ADR-0008).
        // The code grows with every release of either, as both are installed over each other; the television's is
        // the higher one, because test builds are made without `-Ptv` and are tried there too.
        val tv = providers.gradleProperty("tv").isPresent
        versionCode = if (tv) 8 else 7
        versionName = if (tv) "0.3.1" else "0.3.1"
        buildConfigField("boolean", "TV", "$tv")
        // `-PtestBuild=<commit>` makes a build for testers, which keeps a log.
        val testBuild = providers.gradleProperty("testBuild").getOrElse("")
        buildConfigField("String", "TEST_BUILD", "\"$testBuild\"")
        // The app's name at Google, which is not for the repository; without it signing in is not offered.
        for (name in listOf("GOOGLE_ID", "GOOGLE_SECRET")) {
            val value = providers.environmentVariable("RADIOLET_TV_$name").getOrElse("")
            buildConfigField("String", name, "\"$value\"")
        }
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

    buildFeatures {
        buildConfig = true
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            // So that a tester's crash can be read.
            if (providers.gradleProperty("testBuild").isPresent) proguardFiles("tester.pro")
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
