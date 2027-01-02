import javax.tools.*;
import java.util.*;

public class Helper {
    public static void main(String[] args) throws Exception {
        if (args.length < 2) {
            System.err.println("usage: Helper <output-dir> <source-path> <files...>");
            System.exit(2);
        }
        String outDir = args[0];
        String sourcePath = args[1];
        List<String> files = Arrays.asList(args).subList(2, args.length);

        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        if (compiler == null) {
            System.err.println("{\"error\":\"no_compiler_found\"}");
            System.exit(2);
        }

        DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
        StandardJavaFileManager fm = compiler.getStandardFileManager(diagnostics, null, null);
        Iterable<? extends JavaFileObject> units = fm.getJavaFileObjectsFromStrings(files);

        List<String> options = new ArrayList<>(List.of("-d", outDir));
        if (!sourcePath.isEmpty()) {
            options.add("-sourcepath");
            options.add(sourcePath);
        }

        JavaCompiler.CompilationTask task = compiler.getTask(
            null, fm, diagnostics, options, null, units);
        task.call();

        for (Diagnostic<? extends JavaFileObject> d : diagnostics.getDiagnostics()) {
            long startPosition = d.getStartPosition();
            long endPosition = d.getEndPosition();
            String source = d.getSource() == null
                ? ""
                : d.getSource().getCharContent(true).toString();
            long line = d.getLineNumber();
            long column = d.getColumnNumber();
            if (startPosition >= 0 && d.getSource() != null) {
                long[] start = lineAndColumn(source, startPosition);
                line = start[0];
                column = start[1];
            }
            long endLine = line;
            long endColumn = column + 1;
            if (endPosition != Diagnostic.NOPOS && endPosition >= 0 && d.getSource() != null) {
                long[] end = lineAndColumn(source, endPosition);
                endLine = end[0];
                endColumn = end[1];
            }
            System.out.printf(
                "{\"file\":%s,\"line\":%d,\"column\":%d,\"endLine\":%d,\"endColumn\":%d,\"severity\":\"%s\",\"message\":%s}%n",
                d.getSource() == null ? "\"\"" : jsonString(d.getSource().getName()),
                line, column, endLine, endColumn, d.getKind(),
                jsonString(d.getMessage(null)));
        }
        fm.close();
    }

    static long[] lineAndColumn(String source, long offset) {
        int end = (int) Math.max(0, Math.min(offset, source.length()));
        long line = 1;
        long column = 1;
        for (int index = 0; index < end; index++) {
            char character = source.charAt(index);
            if (character == '\r') {
                if (index + 1 < end && source.charAt(index + 1) == '\n') {
                    index++;
                }
                line++;
                column = 1;
            } else if (character == '\n') {
                line++;
                column = 1;
            } else {
                column++;
            }
        }
        return new long[] { line, column };
    }

    static String jsonString(String s) {
        StringBuilder json = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char character = s.charAt(i);
            switch (character) {
                case '"' -> json.append("\\\"");
                case '\\' -> json.append("\\\\");
                case '\b' -> json.append("\\b");
                case '\f' -> json.append("\\f");
                case '\n' -> json.append("\\n");
                case '\r' -> json.append("\\r");
                case '\t' -> json.append("\\t");
                default -> {
                    if (character < 0x20) {
                        json.append(String.format("\\u%04x", (int) character));
                    } else {
                        json.append(character);
                    }
                }
            }
        }
        return json.append('"').toString();
    }
}
