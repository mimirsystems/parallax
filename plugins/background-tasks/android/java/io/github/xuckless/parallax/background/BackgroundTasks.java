// Ported from 0xtlt/prismsdk crates/prism-cli/platform/android/java/dev/prism/PrismJob.java @ d8dad48 (`schedule`, `jobId`, `onStartJob`,
// `onStopJob`, `finished`). Copyright (c) 2026 Prism contributors. MIT, see third_party/prism/LICENSE. The idea follows Expo's
// expo-background-task BackgroundTaskScheduler.kt @ e9e324c (MIT, third_party/expo/LICENSE: a periodic job with a network and a
// charging constraint). Dropped: `PrismHost`, widget actions and refreshes. Changed: the job is told to Rust as an event
// (`run`, `expired`) after starting the app with no window (ParallaxStartWithoutWindow); answers go to Rust's pointer.

package io.github.xuckless.parallax.background;

import android.app.job.JobInfo;
import android.app.job.JobParameters;
import android.app.job.JobScheduler;
import android.app.job.JobService;
import android.content.ComponentName;
import android.content.Context;
import android.os.PersistableBundle;
import io.github.xuckless.parallax.ParallaxStartWithoutWindow;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONObject;

/** Background tasks through JobScheduler. {@code reply} is Rust's pointer, given back once. Main thread only. */
public final class BackgroundTasks {
    private BackgroundTasks() {}

    private static final String TASK = "parallax.task";
    private static final Map<String, JobParameters> running = new HashMap<>();
    private static Job service;
    /** Events from before Rust listened (a job that started the app), sent by {@link #watch}. */
    private static final List<String[]> held = new ArrayList<>();
    private static boolean listening;

    /** {@code schedule} (JSON), {@code cancel} (the id) or {@code finished} (the id, a newline, true or false). */
    public static void call(Context context, long reply, String name, String argument) {
        try {
            switch (name) {
                case "schedule":
                    schedule(context, new JSONObject(argument));
                    break;
                case "cancel":
                    context.getSystemService(JobScheduler.class).cancel(jobId(argument));
                    break;
                case "finished":
                    int line = argument.indexOf('\n');
                    finished(argument.substring(0, line), argument.substring(line + 1).equals("true"));
                    break;
                default:
                    nativeAnswer(reply, "failed", "unknown call");
                    return;
            }
            nativeAnswer(reply, null, "done");
        } catch (Exception e) {
            nativeAnswer(reply, "failed", String.valueOf(e.getMessage()));
        }
    }

    /** Sends what was held, and what comes from now on. */
    public static void watch(Context context) {
        listening = true;
        List<String[]> now = new ArrayList<>(held);
        held.clear();
        for (String[] event : now) nativeEvent(event[0], event[1]);
    }

    static void tell(Context context, String name, String id) {
        String json = "{\"id\":" + JSONObject.quote(id) + "}";
        if (listening) nativeEvent(name, json);
        else held.add(new String[] {name, json});
        ParallaxStartWithoutWindow.start(context);
    }

    static int jobId(String task) {
        return ("parallax:" + task).hashCode();
    }

    /** {@code {id, every (s), network, power}}. Keeps a pending job that has not changed: rescheduling would restart its period. */
    private static void schedule(Context c, JSONObject p) throws Exception {
        String task = p.getString("id");
        long every = Math.max(JobInfo.getMinPeriodMillis(), p.optLong("every", 900) * 1000);
        boolean network = p.optBoolean("network"), power = p.optBoolean("power");
        JobScheduler js = c.getSystemService(JobScheduler.class);
        JobInfo pending = js.getPendingJob(jobId(task));
        if (pending != null && pending.getIntervalMillis() == every
                && (pending.getRequiredNetwork() != null) == network
                && pending.isRequireCharging() == power) {
            return;
        }
        PersistableBundle extras = new PersistableBundle();
        extras.putString(TASK, task);
        JobInfo job = new JobInfo.Builder(jobId(task), new ComponentName(c, Job.class))
                .setPeriodic(every)
                .setPersisted(true) // Survives restarts (RECEIVE_BOOT_COMPLETED).
                .setRequiredNetworkType(network ? JobInfo.NETWORK_TYPE_ANY : JobInfo.NETWORK_TYPE_NONE)
                .setRequiresCharging(power)
                .setExtras(extras)
                .build();
        if (js.schedule(job) != JobScheduler.RESULT_SUCCESS) throw new Exception("JobScheduler refused the job");
    }

    private static void finished(String task, boolean ok) {
        JobParameters p = running.remove(task);
        if (p != null && service != null) service.jobFinished(p, !ok);
    }

    /** The system's call: the job is due. */
    public static final class Job extends JobService {
        @Override
        public boolean onStartJob(JobParameters params) {
            String task = params.getExtras().getString(TASK);
            if (task == null) return false;
            service = this;
            running.put(task, params);
            tell(this, "run", task);
            return true; // Rust calls jobFinished when the task ends.
        }

        @Override
        public boolean onStopJob(JobParameters params) {
            String task = params.getExtras().getString(TASK);
            if (task != null && running.remove(task) != null) tell(this, "expired", task);
            return true; // Try again later.
        }
    }

    private static native void nativeAnswer(long reply, String errorName, String text);

    private static native void nativeEvent(String name, String json);
}
