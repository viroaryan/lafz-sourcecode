package app.lafz

/** What sort of writing the app being typed in is for. */
enum class Place(val title: String, val apps: String) {
    Personal("Personal messages", "WhatsApp, Telegram, Instagram"),
    Work("Work chat", "Slack, Teams, LinkedIn"),
    Email("Email", "Gmail, Outlook"),
    Other("Everywhere else", "Notes, documents, search");

    companion object {
        private val EMAIL = listOf("com.google.android.gm", "outlook", "mail", "email")
        private val WORK = listOf("slack", "teams", "linkedin", "notion", "asana", "jira", "zoom", "com.google.android.apps.dynamite")
        private val PERSONAL = listOf("whatsapp", "telegram", "instagram", "facebook", "messenger", "discord", "signal", "snapchat", "messaging", "arattai", "sharechat")
        fun of(pkg: String?): Place {
            val p = pkg.orEmpty().lowercase()
            return when {
                PERSONAL.any { it in p } -> Personal
                WORK.any { it in p } -> Work
                EMAIL.any { it in p } -> Email
                else -> Other
            }
        }
    }
}
