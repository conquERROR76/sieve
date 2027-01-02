import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

val keystorePropsFile = rootProject.file("keystore.properties")
val keystoreProps = Properties().apply {
    if (keystorePropsFile.exists()) {
        keystorePropsFile.inputStream().use { load(it) }
    }
}

android {
    namespace = "com.sieve.android"
    compileSdk {
        version = release(37)
    }

    defaultConfig {
        applicationId = "com.sieve.android"
        minSdk = 26
        targetSdk = 37
        versionCode = 16
        versionName = "1.2.1"
        buildConfigField("boolean", "FIELD_TEST_LOGS", "true")
        buildConfigField("boolean", "FIELD_TEST_MODE", "false")
        buildConfigField("boolean", "IS_PLAY_STORE", "false")
        manifestPlaceholders["appLabel"] = "Sieve NetTools"

        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a")
        }

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    flavorDimensions += "distribution"
    productFlavors {
        create("direct") {
            dimension = "distribution"
            applicationId = "com.sieve.android"
            ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64", "x86") }
            buildConfigField("boolean", "IS_PLAY_STORE", "false")
        }
        create("playStore") {
            dimension = "distribution"
            applicationId = "com.bykyo.sieve"
            buildConfigField("boolean", "IS_PLAY_STORE", "true")
            buildConfigField("boolean", "FIELD_TEST_LOGS", "false")
        }
    }

    signingConfigs {
        if (keystorePropsFile.exists()) {
            create("releaseUpload") {
                storeFile = file(keystoreProps.getProperty("storeFile"))
                storePassword = keystoreProps.getProperty("storePassword")
                keyAlias = keystoreProps.getProperty("keyAlias")
                keyPassword = keystoreProps.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            if (keystorePropsFile.exists()) {
                signingConfig = signingConfigs.getByName("releaseUpload")
            }
            optimization {
                enable = true
                packageScope = setOf("androidx.**", "kotlin.**", "kotlinx.**")
                keepRules { files.add(file("proguard-rules.pro")) }
            }
        }
        create("fieldTest") {
            initWith(getByName("release"))
            signingConfig = signingConfigs.getByName("debug")
            matchingFallbacks += listOf("release", "debug")
            buildConfigField("boolean", "FIELD_TEST_LOGS", "false")
            buildConfigField("boolean", "FIELD_TEST_MODE", "false")
            manifestPlaceholders["appLabel"] = "Sieve NetTools"
            optimization {
                enable = true
                packageScope = setOf("androidx.**", "kotlin.**", "kotlinx.**")
                keepRules { files.add(file("proguard-rules.pro")) }
            }
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
}

// Keep direct updates compatible with the original GitHub signing certificate.
androidComponents {
    onVariants(selector().withFlavor("distribution" to "direct").withBuildType("release")) { variant ->
        variant.signingConfig.setConfig(android.signingConfigs.getByName("debug"))
    }
}

dependencies {
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.10.0")
    implementation("androidx.work:work-runtime-ktx:2.10.5")
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.material.icons.extended)
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation("com.google.zxing:core:3.5.3")
    testImplementation(libs.junit)
    testImplementation("org.json:json:20240303")
    androidTestImplementation(platform(libs.androidx.compose.bom))
    androidTestImplementation(libs.androidx.compose.ui.test.junit4)
    androidTestImplementation(libs.androidx.espresso.core)
    androidTestImplementation(libs.androidx.junit)
    debugImplementation(libs.androidx.compose.ui.test.manifest)
    debugImplementation(libs.androidx.compose.ui.tooling)
}