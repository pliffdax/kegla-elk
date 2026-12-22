// Copyright (c) 2026 the Arkush authors.
// SPDX-License-Identifier: EPL-2.0
//
// Arkush's own code: writes the corpus part of tests/fixtures/networksimplex/ (see capture.sh).

import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

import org.eclipse.elk.alg.common.networksimplex.NsCapture;
import org.eclipse.elk.alg.layered.options.LayeredMetaDataProvider;
import org.eclipse.elk.core.RecursiveGraphLayoutEngine;
import org.eclipse.elk.core.data.LayoutMetaDataService;
import org.eclipse.elk.core.options.CoreOptions;
import org.eclipse.elk.core.util.BasicProgressMonitor;
import org.eclipse.elk.graph.ElkNode;
import org.eclipse.elk.graph.json.JsonImporter;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;

/**
 * Runs the Java oracle with NsCapture on every case of the corpus the way elkjs's ElkJs.layout does
 * (as docs/evidence/flow/elk-corpus/java/RunCorpus.java does) and writes one line per case:
 * {@code {"id":"<set>:<case>","calls":[...]}}, plus {@code "throws"} when a captured call threw.
 * Checks that the layout still equals the corpus's elk.out.json (or that it throws where elkjs threw).
 *
 * usage: java -cp <oracle classes>:<jars>/lib-unsigned/* CaptureCorpus.java <unpacked corpus> <out.jsonl>
 * where <unpacked corpus>/<set>/ holds the contents of crates/arkush-flow/tests/golden/elk/<set>.tar.zst.
 */
public class CaptureCorpus {
    static final String[] SETS = { "protocol", "stategraph", "class", "er", "fallback" };

    public static void main(String[] args) throws IOException {
        Path root = Path.of(args[0]);
        LayoutMetaDataService.getInstance()
                .registerLayoutMetaDataProviders(new CoreOptions(), new LayeredMetaDataProvider());
        int cases = 0, calls = 0, same = 0, wrong = 0;
        try (PrintStream out = new PrintStream(Files.newOutputStream(Path.of(args[1])), false, "UTF-8")) {
            for (String set : SETS) {
                Path dir = root.resolve(set);
                List<String> index = Files.readAllLines(dir.resolve("index.json"), StandardCharsets.UTF_8);
                for (String line : index) {
                    String id = JsonParser.parseString(line).getAsJsonObject().get("id").getAsString();
                    Path caseDir = dir.resolve(id);
                    JsonObject graph = JsonParser.parseString(
                            Files.readString(caseDir.resolve("elk.in.json"))).getAsJsonObject();
                    NsCapture.reset();
                    String error = null;
                    try {
                        JsonImporter importer = new JsonImporter();
                        ElkNode elkGraph = importer.transform(graph);
                        new RecursiveGraphLayoutEngine().layout(elkGraph, new BasicProgressMonitor());
                        importer.transferLayout(elkGraph);
                    } catch (RuntimeException e) {
                        error = e.toString();
                    }
                    Path expected = caseDir.resolve("elk.out.json");
                    boolean ok = Files.exists(expected)
                            ? error == null && JsonParser.parseString(Files.readString(expected)).equals(graph)
                            : error != null;
                    if (!ok) {
                        wrong++;
                        System.err.println(set + ":" + id + ": layout differs from the corpus"
                                + (error == null ? "" : " (" + error + ")"));
                    }
                    StringBuilder sb = new StringBuilder();
                    sb.append("{\"id\":\"").append(set).append(':').append(id).append("\",\"calls\":[");
                    for (int i = 0; i < NsCapture.EVENTS.size(); i++) {
                        String ev = NsCapture.EVENTS.get(i);
                        sb.append(i == 0 ? "" : ",").append(ev);
                        if (ev.contains("\"g\":\"same\"")) {
                            same++;
                        }
                    }
                    sb.append(']');
                    if (NsCapture.unfinished()) {
                        sb.append(",\"throws\":").append(new com.google.gson.JsonPrimitive(String.valueOf(error)));
                    }
                    sb.append('}');
                    out.println(sb);
                    cases++;
                    calls += NsCapture.EVENTS.size();
                }
            }
        }
        System.out.println(cases + " cases, " + calls + " calls (" + same + " on the previous call's graph), "
                + wrong + " layouts not equal to the corpus");
    }
}
