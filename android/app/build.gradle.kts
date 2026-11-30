import org.gradle.process.ExecOperations
import javax.inject.Inject

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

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

        ndk {
            abiFilters.add("arm64-v8a")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }

    buildFeatures {
        compose = true
    }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.material3)
    implementation(libs.compose.material.icons.core)
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.activity.compose)
    implementation(libs.core.ktx)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.lifecycle.viewmodel.compose)
    implementation(libs.navigation3.runtime)
    implementation(libs.navigation3.ui)
    implementation(libs.jna) { artifact { type = "aar" } } // the jar lacks the Android libjnidispatch.so
    implementation(libs.kotlinx.coroutines.android)
}

abstract class CargoBuildTask @Inject constructor(
    private val exec: ExecOperations
) : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val cargoFiles: ConfigurableFileCollection

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        val repoRoot = project.rootDir.parentFile
        val androidHome = System.getenv("ANDROID_HOME") ?: "${System.getProperty("user.home")}/Android/Sdk"
        val ndkDir = File(androidHome, "ndk/30.0.16248370")
        val out = outputDir.get().asFile

        exec.exec {
            workingDir = repoRoot
            environment("ANDROID_HOME", androidHome)
            environment("ANDROID_NDK_HOME", ndkDir.absolutePath)
            commandLine(
                "cargo", "ndk",
                "-t", "arm64-v8a",
                "--platform", "29",
                "-o", out.absolutePath,
                "build", "--release",
                "-p", "netandroid"
            )
        }
    }
}

abstract class UniffiBindingsTask @Inject constructor(
    private val exec: ExecOperations
) : DefaultTask() {
    @get:InputDirectory
    abstract val jniLibsDir: DirectoryProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val repoRoot = project.rootDir.parentFile
        val libPath = jniLibsDir.get().file("arm64-v8a/libnetandroid.so").asFile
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
    jniLibsDir.set(cargoBuild.flatMap { it.outputDir })
    outputDir.set(layout.buildDirectory.dir("generated/uniffi"))
}

androidComponents {
    onVariants { variant ->
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoBuild, CargoBuildTask::outputDir)
        variant.sources.kotlin?.addGeneratedSourceDirectory(uniffiBindings, UniffiBindingsTask::outputDir)
    }
}
