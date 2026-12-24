package android.database

/** As on a device. The one that Android has for tests loses its message. */
open class SQLException
@JvmOverloads
constructor(message: String? = null, cause: Throwable? = null) :
    RuntimeException(message, cause)
