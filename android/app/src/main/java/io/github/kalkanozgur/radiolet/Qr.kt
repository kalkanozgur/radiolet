package io.github.kalkanozgur.radiolet

/** A QR code of the one size that this app needs: version 5 with error correction L and mask 0, for up to 106 bytes. */
object Qr {
    const val SIDE = 37
    const val MOST = 106
    private const val DATA = 108
    private const val CHECK = 26

    /** Level L and mask 0 with their own check bits, from the standard. */
    private const val FORMAT = 0b111011111000100

    /** The dark squares, by row and column. */
    fun of(text: String): Array<BooleanArray> {
        val dark = Array(SIDE) { BooleanArray(SIDE) }
        val fixed = Array(SIDE) { BooleanArray(SIDE) }
        fun set(x: Int, y: Int, on: Boolean) {
            if (x !in 0 until SIDE || y !in 0 until SIDE) return
            dark[y][x] = on
            fixed[y][x] = true
        }
        for (i in 0 until SIDE) {
            set(6, i, i % 2 == 0)
            set(i, 6, i % 2 == 0)
        }
        for ((x, y) in listOf(3 to 3, SIDE - 4 to 3, 3 to SIDE - 4)) {
            for (dy in -4..4) for (dx in -4..4) set(x + dx, y + dy, maxOf(Math.abs(dx), Math.abs(dy)) !in intArrayOf(2, 4))
        }
        for (dy in -2..2) for (dx in -2..2) set(30 + dx, 30 + dy, maxOf(Math.abs(dx), Math.abs(dy)) != 1)
        fun format(bit: Int) = FORMAT shr bit and 1 == 1
        for (i in 0..14) {
            if (i < 8) set(8, if (i < 6) i else i + 1, format(i)) else set(if (i == 8) 7 else 14 - i, 8, format(i))
            if (i < 8) set(SIDE - 1 - i, 8, format(i)) else set(8, SIDE - 15 + i, format(i))
        }
        set(8, SIDE - 8, true)

        val words = words(text.toByteArray())
        var bit = 0
        var right = SIDE - 1
        var up = true
        while (right > 0) {
            if (right == 6) right--
            for (step in 0 until SIDE) {
                val y = if (up) SIDE - 1 - step else step
                for (x in intArrayOf(right, right - 1)) {
                    if (fixed[y][x]) continue
                    val on = bit < words.size * 8 && words[bit / 8] shr (7 - bit % 8) and 1 == 1
                    dark[y][x] = on != ((x + y) % 2 == 0)
                    bit++
                }
            }
            up = !up
            right -= 2
        }
        return dark
    }

    /** The text with its length before it and filling after it, and then the check words. */
    private fun words(text: ByteArray): IntArray {
        require(text.size <= MOST)
        val bits = StringBuilder("0100")
        fun add(byte: Int) = bits.append(byte.toString(2).padStart(8, '0'))
        add(text.size)
        for (byte in text) add(byte.toInt() and 255)
        bits.append("0000")
        for (i in 0 until DATA - bits.length / 8) add(if (i % 2 == 0) 0xEC else 0x11)
        val data = IntArray(DATA) { bits.substring(it * 8, it * 8 + 8).toInt(2) }

        var divisor = intArrayOf(1)
        var root = 1
        repeat(CHECK) {
            val old = divisor
            divisor = IntArray(old.size + 1) { i -> (old.getOrElse(i) { 0 }) xor times(old.getOrElse(i - 1) { 0 }, root) }
            root = times(root, 2)
        }
        val rest = data + IntArray(CHECK)
        for (i in data.indices) {
            val factor = rest[i]
            for (j in divisor.indices) rest[i + j] = rest[i + j] xor times(divisor[j], factor)
        }
        return data + rest.copyOfRange(DATA, rest.size)
    }

    /** In the field of 256 numbers that QR codes reckon in. */
    private fun times(a: Int, b: Int): Int {
        var product = 0
        for (i in 7 downTo 0) {
            product = (product shl 1) xor ((product shr 7) * 0x11D)
            if (b shr i and 1 == 1) product = product xor a
        }
        return product
    }
}
