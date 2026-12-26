plugins {
    id("com.android.application")
}

android {
    namespace = "org.shurufa.ime"
    compileSdk = 34

    defaultConfig {
        applicationId = "org.shurufa.ime"
        minSdk = 24
        targetSdk = 34
        versionCode = 1
        versionName = "0.1.0"
    }

    externalNativeBuild {
        cmake {
            path = file("src/main/jni/CMakeLists.txt")
        }
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs("src/main/jniLibs")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        jniLibs.keepLibs.add("libshurufa_core.so")
    }
}
