package dev.vantage.agent;

import java.lang.reflect.Method;
import net.minecraft.client.Minecraft;
import net.minecraft.unmapped.C_24654288;
import net.minecraft.unmapped.C_57778754;
import net.minecraft.unmapped.C_88708284;
import net.minecraft.unmapped.C_94584382;

/** Reflection self-test for the fixed Ornithe 1.8.9 Calamus HUD bindings. */
public final class OrnitheProbeTest {
    private OrnitheProbeTest() {}

    private static void check(boolean condition, String message) {
        if (!condition) {
            throw new AssertionError(message);
        }
    }

    private static void near(float actual, float expected, String label) {
        if (Math.abs(actual - expected) > 0.001f) {
            throw new AssertionError(label + ": expected " + expected + ", got " + actual);
        }
    }

    public static void main(String[] args) throws Exception {
        Minecraft client = Minecraft.m_20213497();
        C_57778754 player = new C_57778754();
        player.f_78826675 = 12.7;
        player.f_31030949 = 64.2;
        player.f_97691941 = -3.9;
        player.f_29439708.f_52412003 = new C_88708284[] {
            new C_88708284(new Object(), 100, 20),
            new C_88708284(new Object(), 50, 0),
            null,
            new C_88708284(null, 0, 0)
        };
        client.f_28396371 = player;
        C_24654288 hit = client.f_81460813;
        hit.f_38514196 = new Object();
        hit.f_94083482 = new C_94584382(15.7, 66.2, -3.9);

        Class<?> probe = Class.forName("dev.vantage.agent.HudBridge$GameStateProbe");
        Method read = probe.getDeclaredMethod("read");
        read.setAccessible(true);
        float[] state = (float[]) read.invoke(null);
        check(state != null && state.length >= 6, "expected a game state");
        near(state[0], 12f, "x");
        near(state[1], 64f, "y");
        near(state[2], -4f, "z");
        near(state[3], 7f, "armor");
        near(state[4], 130f, "durability");
        near(state[5], 3.02397f, "reach");

        hit.f_38514196 = null;
        float[] noEntity = (float[]) read.invoke(null);
        check(noEntity != null, "expected state without crosshair entity");
        near(noEntity[5], 0f, "reach without entity");

        client.f_26407825 = null;
        check(read.invoke(null) == null, "expected null state while world is unloaded");
        System.out.println("ornithe-probe-selftest: ok");
    }
}
