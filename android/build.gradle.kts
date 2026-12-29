plugins {
    id("com.android.application") version "9.5.3" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.5.0" apply false
}
// LAFZ_BUILD_DIR moves the build output off a slow disk
System.getenv("LAFZ_BUILD_DIR")?.let { d -> allprojects { layout.buildDirectory.set(file("$d/${project.name}")) } }
