import org.gradle.process.ExecOperations
import java.io.File
import javax.inject.Inject

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.roborazzi)
}

roborazzi { outputDir.set(file("src/test/screenshots")) }

val abisProperty = providers.gradleProperty("netwarden.abis")
val targetAbis: List<String> = abisProperty.orNull
    ?.split(",")
    ?.map { it.trim() }
    ?.filter { it.isNotEmpty() }
    ?.takeIf { it.isNotEmpty() }
    ?: listOf("arm64-v8a", "armeabi-v7a", "x86_64")

val keystorePath = System.getenv("NETWARDEN_KEYSTORE")
    ?: providers.gradleProperty("NETWARDEN_KEYSTORE").orNull
val hasReleaseSigning = !keystorePath.isNullOrBlank()

android {
    namespace = "me.anisabdellatif.netwarden"

    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "me.anisabdellatif.netwarden"
        minSdk = 29
        targetSdk = 37
        versionCode = 1
        versionName = "1.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"

        ndk {
            abiFilters.addAll(targetAbis)
        }
    }

    signingConfigs {
        create("release") {
            if (hasReleaseSigning) {
                val keystoreFile = File(keystorePath!!)
                storeFile = if (keystoreFile.isAbsolute) keystoreFile else rootProject.file(keystorePath)
                storePassword = System.getenv("NETWARDEN_KEYSTORE_PASSWORD")
                    ?: providers.gradleProperty("NETWARDEN_KEYSTORE_PASSWORD").orNull
                keyAlias = System.getenv("NETWARDEN_KEY_ALIAS")
                    ?: providers.gradleProperty("NETWARDEN_KEY_ALIAS").orNull
                keyPassword = System.getenv("NETWARDEN_KEY_PASSWORD")
                    ?: providers.gradleProperty("NETWARDEN_KEY_PASSWORD").orNull
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            if (hasReleaseSigning) {
                signingConfig = signingConfigs.getByName("release")
            } else {
                signingConfig = signingConfigs.getByName("debug")
                logger.warn("release APK signed with the debug key")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }

    buildFeatures {
        compose = true
    }

    testOptions {
        unitTests.isIncludeAndroidResources = true
    }
}

// Host build of the uniffi cdylib so JVM unit tests can load `netandroid` through JNA.
// The target dir may be relocated (~/.cargo/config.toml), so ask cargo instead of assuming ./target.
fun cargoTargetDir(): File {
    val out = ProcessBuilder("cargo", "metadata", "--format-version", "1", "--no-deps")
        .directory(rootDir.parentFile).start().inputStream.bufferedReader().readText()
    return File(Regex(""""target_directory":"([^"]+)"""").find(out)!!.groupValues[1])
}
val cargoHostBuild = tasks.register<Exec>("cargoHostBuild") {
    workingDir = rootDir.parentFile
    commandLine("cargo", "build", "-p", "netandroid")
}
tasks.withType<Test>().configureEach {
    dependsOn(cargoHostBuild)
    doFirst { systemProperty("jna.library.path", File(cargoTargetDir(), "debug").absolutePath) }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.material3)
    implementation(libs.compose.material.icons.core)
    implementation(libs.compose.material.icons.extended)
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.compose.adaptive)
    implementation(libs.compose.adaptive.layout)
    implementation(libs.compose.adaptive.navigation3)
    implementation(libs.activity.compose)
    implementation(libs.core.ktx)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.lifecycle.viewmodel.compose)
    implementation(libs.navigation3.runtime)
    implementation(libs.navigation3.ui)
    implementation(libs.jna) { artifact { type = "aar" } } // the jar lacks the Android libjnidispatch.so
    implementation(libs.kotlinx.coroutines.android)

    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(libs.jna) // desktop natives; the @aar above only has Android ones
    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.compose.ui.test.junit4)
    testImplementation(libs.robolectric)
    testImplementation(libs.roborazzi)
    testImplementation(libs.roborazzi.compose)

    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test.junit4)
    androidTestImplementation(libs.androidx.test.ext.junit)
    androidTestImplementation(libs.androidx.test.runner)

    debugImplementation(libs.compose.ui.test.manifest)
}

abstract class CargoBuildTask @Inject constructor(
    private val exec: ExecOperations
) : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val cargoFiles: ConfigurableFileCollection

    @get:Input
    abstract val abis: ListProperty<String>

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        val repoRoot = project.rootDir.parentFile
        val androidHome = System.getenv("ANDROID_HOME") ?: "${System.getProperty("user.home")}/Android/Sdk"
        val ndkDir = File(androidHome, "ndk/30.0.16248370")
        val out = outputDir.get().asFile

        out.deleteRecursively()
        out.mkdirs()

        val cmd = mutableListOf("cargo", "ndk")
        abis.get().forEach { abi ->
            cmd.add("-t")
            cmd.add(abi)
        }
        cmd.addAll(
            listOf(
                "--platform", "29",
                "-o", out.absolutePath,
                "build", "--release",
                "-p", "netandroid"
            )
        )

        exec.exec {
            workingDir = repoRoot
            environment("ANDROID_HOME", androidHome)
            environment("ANDROID_NDK_HOME", ndkDir.absolutePath)
            commandLine(cmd)
        }
    }
}

abstract class UniffiBindingsTask @Inject constructor(
    private val exec: ExecOperations
) : DefaultTask() {
    @get:InputDirectory
    abstract val jniLibsDir: DirectoryProperty

    @get:Input
    abstract val abis: ListProperty<String>

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val repoRoot = project.rootDir.parentFile
        val arm64Lib = jniLibsDir.get().file("arm64-v8a/libnetandroid.so").asFile
        val libPath = if (arm64Lib.exists()) {
            arm64Lib
        } else {
            val firstAbi = abis.get().firstOrNull() ?: "arm64-v8a"
            jniLibsDir.get().file("$firstAbi/libnetandroid.so").asFile
        }
        val out = outputDir.get().asFile
        out.mkdirs()

        exec.exec {
            workingDir = repoRoot
            commandLine(
                "cargo", "run",
                "-p", "uniffi-bindgen",
                "--",
                "generate",
                "--library", libPath.absolutePath,
                "--language", "kotlin",
                "--no-format",
                "--out-dir", out.absolutePath
            )
        }
    }
}

val cargoBuild = tasks.register<CargoBuildTask>("cargoBuild") {
    abis.set(targetAbis)
    outputDir.set(layout.buildDirectory.dir("rustJniLibs"))
    val repoRootDir = rootDir.parentFile
    cargoFiles.from(
        fileTree(repoRootDir) {
            include("Cargo.toml", "Cargo.lock", "crates/**/*.rs", "crates/**/Cargo.toml")
        }
    )
}

val uniffiBindings = tasks.register<UniffiBindingsTask>("uniffiBindings") {
    dependsOn(cargoBuild)
    abis.set(targetAbis)
    jniLibsDir.set(cargoBuild.flatMap { it.outputDir })
    outputDir.set(layout.buildDirectory.dir("generated/uniffi"))
}

androidComponents {
    onVariants { variant ->
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoBuild, CargoBuildTask::outputDir)
        variant.sources.kotlin?.addGeneratedSourceDirectory(uniffiBindings, UniffiBindingsTask::outputDir)
    }
}
