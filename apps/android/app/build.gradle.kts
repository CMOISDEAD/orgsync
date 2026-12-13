import javax.inject.Inject

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

val repoRoot = rootDir.parentFile.parentFile
val rustAbis = listOf("arm64-v8a", "x86_64")
val jniLibsDir = layout.projectDirectory.dir("src/main/jniLibs")

android {
    namespace = "dev.orgsync.android"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }

    defaultConfig {
        applicationId = "dev.orgsync.android"
        minSdk = 28
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
        ndk { abiFilters += rustAbis }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }

    buildFeatures { compose = true }

}

kotlin {
    jvmToolchain(21)
}

val buildRust = tasks.register<Exec>("buildRust") {
    workingDir = repoRoot
    val args = mutableListOf("cargo", "ndk")
    rustAbis.forEach { args += listOf("-t", it) }
    args += listOf("-P", "28", "-o", jniLibsDir.asFile.absolutePath, "build", "--release", "-p", "orgsync-mobile")
    commandLine(args)
    inputs.dir(File(repoRoot, "crates"))
    outputs.dir(jniLibsDir)
}

abstract class UniffiBindings @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:InputFile
    abstract val library: RegularFileProperty

    @get:Internal
    abstract val workspace: DirectoryProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        exec.exec {
            workingDir = workspace.get().asFile
            commandLine(
                "cargo", "run", "--quiet", "-p", "orgsync-mobile", "--features", "bindgen", "--bin", "uniffi-bindgen", "--",
                "generate", "--library", library.get().asFile.absolutePath, "--language", "kotlin", "--no-format",
                "--out-dir", out.absolutePath,
            )
        }
    }
}

val generateBindings = tasks.register<UniffiBindings>("generateBindings") {
    dependsOn(buildRust)
    workspace.set(repoRoot)
    library.set(File(repoRoot, "target/aarch64-linux-android/release/liborgsync_mobile.so"))
}

androidComponents {
    onVariants { variant ->
        variant.sources.java?.addGeneratedSourceDirectory(generateBindings, UniffiBindings::outputDir)
    }
}

tasks.named("preBuild") { dependsOn(buildRust) }

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.material3)
    implementation(libs.compose.material.icons)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.androidx.core)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.work)
    implementation(libs.kotlinx.coroutines.android)
    implementation("${libs.jna.get()}@aar")
}
